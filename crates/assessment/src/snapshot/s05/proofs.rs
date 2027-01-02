use super::super::{
    s01::{SectionCodec, SectionDirectory, SectionFrame, SectionKind},
    s06::{self, RecordOutcome},
};
use super::decision::{
    EndpointKey, MAX_CANDIDATES, MAX_EVIDENCE_KEYS, STATUS_AMBIGUOUS, STATUS_RESOLVED, ScanFailure,
    ScanProgress, ScanState, advance_scan, ambiguous_admitted, begin_scan, candidate_kind_admitted,
    evidence_admitted, evidence_count_admitted, path_admitted, project_evidence,
    resolution_admitted, resolution_shape_admitted, status_admitted, traceable_sources,
    verify_unique_endpoint,
};
use super::records::ScanBudget;
use super::{
    BoundContext, CodecError, EdgeSource, Endpoint, EndpointEvidence, EndpointEvidenceSet,
    Reference, ReferenceGrantKey, ReferenceGrants, ReferenceOutcome, ReferenceRelation,
    ReferenceScope, ReferenceSection, ReferenceTerm, RelationTargetMode, Resolution,
    ResolutionStatus, ResourceId, VERSION,
};
use committed::{committed_records, committed_snapshot, current_authority};
use inventory_core::inventory::{InventoryError, Observation};
use inventory_core::record::{Exclusions, Record, SCALAR_ITEM_NAME};
use minicbor::{Decoder, Encoder};
use sha2::{Digest, Sha256};

#[path = "../../../test_support/census.rs"]
mod census;
#[path = "proofs/committed.rs"]
mod committed;
#[path = "proofs/mixed_grants.rs"]
mod mixed_grants;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "global";
const KIND: &str = "a::b::c";
const OTHER_KIND: &str = "a::b::d";
const KEYS: &[&str] = &["a", "b"];

fn endpoint(id: &str) -> Result<Endpoint<'_>, CodecError> {
    Endpoint::new(ACCOUNT, REGION, KIND, id)
}

fn selected_text(value: &str) -> Result<Reference<'_>, CodecError> {
    Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedRootText,
        &[],
        value,
        &[KIND],
    )
}

fn observe(endpoint: Endpoint<'_>, bytes: Vec<u8>) -> Result<Observation, CodecError> {
    let record = Record::from_bytes(bytes).map_err(|_| CodecError::Malformed)?;
    Observation::new(endpoint.resource_key()?, record, &Exclusions::none(), None)
        .map_err(|_| CodecError::Endpoint)
}

fn observed_text(endpoint: Endpoint<'_>, value: &str) -> Result<Observation, CodecError> {
    let mut encoder = Encoder::new(Vec::new());
    encoder
        .map(1)
        .and_then(|encoder| encoder.str(SCALAR_ITEM_NAME))
        .and_then(|encoder| encoder.str(value))
        .map_err(|_| CodecError::Encode)?;
    observe(endpoint, encoder.into_writer())
}

fn observed_fields(endpoint: Endpoint<'_>) -> Result<Observation, CodecError> {
    observe(endpoint, b"\xa3\x18\x65av\x18\x66av\x18\x67aw".to_vec())
}

#[kani::proof]
#[kani::unwind(16)]
fn only_an_exhausted_unique_scan_projects_both_evidence_keys() {
    let first: u8 = kani::any();
    assert_eq!(
        check_scan(first & 3, kani::any(), kani::any(), kani::any()),
        Ok(())
    );
}

fn check_scan(
    first: u8,
    second: bool,
    determinate: bool,
    source_seen: bool,
) -> Result<(), CodecError> {
    let source = endpoint("x")?;
    let target = endpoint("y")?;
    let other = endpoint("z")?;
    let first_match = match first {
        0 => None,
        1 => Some(target.parts()),
        2 => Some(other.parts()),
        _ => Some(source.parts()),
    };
    let third = if determinate {
        Ok(None)
    } else {
        Err(ScanFailure::<()>::Indeterminate)
    };
    let rows = [Ok(first_match), Ok(second.then_some(other.parts())), third];
    let start = begin_scan(rows.len()).ok_or(CodecError::Bound)?;
    let prefix =
        rows.into_iter()
            .try_fold(start, |state, row| match advance_scan(state, Some(row)) {
                ScanProgress::Continue(next) => Ok(next),
                terminal => Err(terminal),
            });
    let first_matched = first_match.is_some();
    let unique_match = first_matched != second;
    let scan = match prefix {
        Err(ScanProgress::Multiple) if first_matched && second => None,
        Ok(state) if !(first_matched && second) => match advance_scan::<()>(state, None) {
            ScanProgress::Exhausted(unique) if determinate && unique_match => Some(unique),
            ScanProgress::NoMatch if determinate && !unique_match => None,
            ScanProgress::IndeterminateEnd if !determinate => None,
            _ => return Err(CodecError::Resolution),
        },
        _ => return Err(CodecError::Resolution),
    };
    let verified = scan.and_then(|scan| {
        verify_unique_endpoint(
            &source.parts(),
            &source_seen.then_some(source.parts()),
            &target.parts(),
            scan,
        )
    });
    let eligible = first == 1 && !second && determinate && source_seen;
    assert_eq!(verified.is_some(), eligible);
    for key in KEYS {
        let projection = project_evidence(verified.as_ref(), KEYS, Some(key), None)
            .map(|((from, to), keys)| (Endpoint::from_parts(from), Endpoint::from_parts(to), keys));
        assert_eq!(projection, eligible.then_some((source, target, KEYS)));
    }
    assert!(project_evidence(verified.as_ref(), KEYS, Some("c"), None).is_none());
    kani::cover!(eligible && verified.is_some());
    kani::cover!(first == 1 && !second && !determinate && source_seen && verified.is_none());
    kani::cover!(first == 1 && second && !determinate && source_seen && verified.is_none());
    kani::cover!(first == 2 && !second && determinate && source_seen && verified.is_none());
    kani::cover!(first == 0 && !second && determinate && source_seen && verified.is_none());
    kani::cover!(first == 1 && !second && determinate && !source_seen && verified.is_none());
    Ok(())
}

#[kani::proof]
#[kani::unwind(16)]
fn a_truncated_scan_reports_census_mismatch() {
    let rejected = scan_after_first_match(2).is_some_and(|state| {
        matches!(
            advance_scan::<()>(state, None),
            ScanProgress::CensusMismatch
        )
    });
    assert!(rejected);
    kani::cover!(rejected);
}

#[kani::proof]
#[kani::unwind(16)]
fn an_oversupplied_scan_reports_census_mismatch() {
    let known: bool = kani::any();
    let matches: bool = kani::any();
    let extra = if known {
        Ok(matches.then_some(EndpointKey(ACCOUNT, REGION, KIND, "z")))
    } else {
        Err(ScanFailure::<()>::Indeterminate)
    };
    let rejected = scan_after_first_match(1).is_some_and(|state| {
        matches!(
            advance_scan(state, Some(extra)),
            ScanProgress::CensusMismatch
        )
    });
    assert!(rejected);
    kani::cover!(known && matches && rejected);
    kani::cover!(known && !matches && rejected);
    kani::cover!(!known && rejected);
}

fn scan_after_first_match(count: usize) -> Option<ScanState<'static>> {
    let first = endpoint("y").ok()?.parts();
    match advance_scan::<()>(begin_scan(count)?, Some(Ok(Some(first)))) {
        ScanProgress::Continue(state) => Some(state),
        _ => None,
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn ambiguous_target_stays_unresolved_across_adjacent_and_invalid_codes() {
    let status: u8 = kani::any();
    let candidates: usize = kani::any();
    let valid: bool = kani::any();
    let shape = resolution_shape_admitted(status, candidates);
    let admitted = resolution_admitted(status, candidates, valid);
    if !valid || candidates > MAX_CANDIDATES || status > 3 || status == 0 {
        assert!(!admitted);
    }
    assert!(
        shape
            == ((status == 1 && candidates == 1)
                || (status == 2 && candidates >= 2 && candidates <= MAX_CANDIDATES)
                || (status == 3 && candidates == 0))
    );
    if admitted {
        assert!(status_admitted(status));
        assert!(valid);
    }
    if admitted && status == 2 {
        assert!(candidates >= 2);
        assert!(ambiguous_admitted(candidates, valid));
        assert!(!resolution_admitted(1, candidates, valid));
        assert!(!resolution_shape_admitted(1, candidates));
    }
    kani::cover!(admitted && status == 1 && candidates == 1 && valid);
    kani::cover!(admitted && status == 2 && candidates == 2 && valid);
    kani::cover!(admitted && status == 2 && candidates == MAX_CANDIDATES && valid);
    kani::cover!(admitted && status == 3 && candidates == 0 && valid);
    kani::cover!(!admitted && status == 2 && candidates == 1 && valid);
    kani::cover!(!admitted && status == 0 && candidates == 1 && valid);
    kani::cover!(!admitted && status == 4 && candidates == 2 && valid);
    kani::cover!(!admitted && status == 2 && candidates == 65 && valid);
    kani::cover!(!admitted && status == 1 && candidates == 2 && valid);
    kani::cover!(!admitted && status == 3 && candidates == 1 && valid);
    kani::cover!(!admitted && status == 2 && candidates == 2 && !valid);
    kani::cover!(!admitted && status == 1 && candidates == 1 && !valid);
}

#[kani::proof]
#[kani::unwind(8)]
fn traceable_evidence_requires_at_least_two_ordered_keys() {
    let count: usize = kani::any();
    let ordered: bool = kani::any();
    let evidence = evidence_admitted(count, ordered);
    let count_admitted = evidence_count_admitted(count);
    let traceable = traceable_sources(count, ordered);
    assert!(count_admitted == (count >= 1 && count <= MAX_EVIDENCE_KEYS));
    assert!(evidence == (count_admitted && ordered));
    assert!(traceable == (count >= 2 && count <= MAX_EVIDENCE_KEYS && ordered));
    if traceable {
        assert!(count >= 2 && evidence);
    }
    kani::cover!(traceable && ordered && count == 2);
    kani::cover!(traceable && ordered && count == MAX_EVIDENCE_KEYS);
    kani::cover!(evidence && !traceable && ordered && count == 1);
    kani::cover!(!evidence && count == 0 && ordered);
    kani::cover!(!evidence && ordered && count == 65);
    kani::cover!(!evidence && !ordered && count == 2);
    kani::cover!(!evidence && ordered && count == 255);
}

#[kani::proof]
#[kani::unwind(257)]
fn production_scan_budget_failure_after_one_match_is_fatal() {
    assert_eq!(scan_at_budget_boundary(kani::any()), Ok(()));
}

fn scan_at_budget_boundary(one_byte_short: bool) -> Result<(), CodecError> {
    const KIND_LOOKUP_CHARGE: u64 = 5;
    const ROW_CHARGES: u64 = 2;
    let to = endpoint("x")?;
    let source = endpoint("y")?;
    let matched = observed_text(to, "v")?;
    let trailing = observed_text(source, "other")?;
    let entries = [
        EndpointEvidence::new(&matched, &[]),
        EndpointEvidence::new(&trailing, &[]),
    ];
    let (directory, file) = committed_records(&entries)?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let mut claim = resolved_text(source, to, "v")?;

    let matched_bytes =
        u64::try_from(matched.record().as_bytes().len()).map_err(|_| CodecError::Bound)?;
    let trailing_bytes =
        u64::try_from(trailing.record().as_bytes().len()).map_err(|_| CodecError::Bound)?;
    let exact = (KIND_LOOKUP_CHARGE + ROW_CHARGES)
        .checked_add(matched_bytes)
        .and_then(|prefix| prefix.checked_add(trailing_bytes))
        .ok_or(CodecError::Bound)?;
    let allowance = exact
        .checked_sub(u64::from(one_byte_short))
        .ok_or(CodecError::Bound)?;
    let mut budget = ScanBudget::new();
    let spent = budget
        .remaining()
        .checked_sub(allowance)
        .ok_or(CodecError::Bound)?;
    budget.debit(spent)?;

    let verified = claim.verify_resolution(&evidence, &mut budget);
    let remainder = budget.remaining();
    if one_byte_short {
        let trailing_budget = trailing_bytes.checked_sub(1).ok_or(CodecError::Bound)?;
        let rejected = matches!(verified, Err(CodecError::Bound));
        assert!(rejected);
        assert_eq!(remainder, trailing_budget);
        kani::cover!(rejected && remainder == trailing_budget);
        return Ok(());
    }

    let proof = verified?;
    assert_eq!(remainder, 0);
    assert_eq!(proof.as_ref().map(|proof| proof.scan_bytes), Some(exact));
    claim.verified = proof;
    let section = ReferenceSection::new(vec![claim])?;
    assert_both_queries(&section, source, &[to]);
    kani::cover!(
        remainder == 0
            && section.edges_for_evidence("a").next().is_some()
            && section.edges_for_evidence("b").next().is_some()
    );
    Ok(())
}

#[kani::proof]
#[kani::unwind(257)]
fn resolver_output_drives_both_evidence_queries() {
    assert_eq!(resolution_reload(kani::any()), Ok(()));
}

fn resolution_reload(missing: bool) -> Result<(), CodecError> {
    let source = endpoint("x")?;
    let to = endpoint("y")?;
    let other = endpoint("z")?;
    let source_record = observed_text(source, "s")?;
    let target_record = observed_text(to, "v")?;
    let trailing_record = observed_text(other, "t")?;
    let entries = [
        EndpointEvidence::new(&source_record, &[]),
        EndpointEvidence::new(&target_record, &[]),
        EndpointEvidence::new(&trailing_record, &[]),
    ];
    let authority = current_authority(&entries)?;
    let valid = ReferenceSection::new(vec![resolved_text(source, to, "v")?])?;
    let broken = if missing {
        resolved_text(source, endpoint("zz")?, "v")?
    } else {
        resolved_text(source, to, "w")?
    };
    let adverse = ReferenceSection::new(vec![resolved_text(source, to, "v")?, broken])?;
    let (directory, file) = committed_snapshot(&entries, &authority, Some(&valid))?;
    let (adverse_directory, adverse_file) =
        committed_snapshot(&entries, &authority, Some(&adverse))?;
    let loaded = ReferenceSection::decode_from_snapshot(&directory, &file, &entries)?;
    assert_both_queries(&loaded, source, &[to]);
    let rejected =
        ReferenceSection::decode_from_snapshot(&adverse_directory, &adverse_file, &entries);
    assert_eq!(rejected, Err(CodecError::Resolution));
    let reloaded = ReferenceSection::decode_from_snapshot(&directory, &file, &entries)?;
    assert_both_queries(&reloaded, source, &[to]);
    let recovered = reloaded.edges_for_evidence("a").next().is_some();
    kani::cover!(missing && rejected.is_err() && recovered);
    kani::cover!(!missing && rejected.is_err() && recovered);
    Ok(())
}

fn resolved_text<'a>(
    source: Endpoint<'a>,
    to: Endpoint<'a>,
    value: &'a str,
) -> Result<ReferenceOutcome<'a>, CodecError> {
    ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("uses", EdgeSource::Model),
        selected_text(value)?,
        to,
        KEYS,
    )
}

#[kani::proof]
#[kani::unwind(257)]
fn committed_incomplete_authority_cannot_project_an_edge() {
    assert_eq!(authority_reload(kani::any(), kani::any()), Ok(()));
}

fn authority_reload(stale: bool, missing_member: bool) -> Result<(), CodecError> {
    let source = endpoint("x")?;
    let to = endpoint("y")?;
    let alternative = Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "z")?;
    let source_record = observed_text(source, "s")?;
    let target_record = observed_text(to, "v")?;
    let alternative_record = observed_text(alternative, "t")?;
    let entries = [&source_record, &target_record, &alternative_record]
        .map(|observation| EndpointEvidence::new(observation, &[]));
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedRootText,
        &[],
        "v",
        &[KIND, OTHER_KIND],
    )?;
    let claim = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("uses", EdgeSource::Model),
        target,
        to,
        KEYS,
    )?;
    let edges = ReferenceSection::new(vec![claim])?;
    let mut authority = current_authority(&entries)?;
    let (directory, file) = committed_snapshot(&entries, &authority, Some(&edges))?;
    let loaded = ReferenceSection::decode_from_snapshot(&directory, &file, &entries)?;
    assert_both_queries(&loaded, source, &[to]);

    let [scope] = authority.scopes.as_mut_slice() else {
        return Err(CodecError::Resolution);
    };
    match (stale, missing_member) {
        (_, true) => authority
            .retirement_members
            .retain(|member| member.resource != 2),
        (true, false) => {
            let Some(latest) = scope.sweeps.iter_mut().max_by_key(|sweep| sweep.sequence) else {
                return Err(CodecError::Resolution);
            };
            latest.authority_complete = false;
            latest.generation = 2;
        }
        (false, false) => {
            let Some(latest) = scope.sweeps.iter_mut().max_by_key(|sweep| sweep.sequence) else {
                return Err(CodecError::Resolution);
            };
            latest.authority_complete = false;
            latest.outcome = RecordOutcome::Partial;
        }
    }
    let (adverse_directory, adverse_file) = committed_snapshot(&entries, &authority, Some(&edges))?;
    let rejected =
        ReferenceSection::decode_from_snapshot(&adverse_directory, &adverse_file, &entries);
    assert_eq!(rejected, Err(CodecError::Resolution));
    let retried = ReferenceSection::decode_from_snapshot(&directory, &file, &entries)?;
    assert_both_queries(&retried, source, &[to]);
    let recovered = retried.edges_for_evidence("b").next().is_some();
    kani::cover!(missing_member && rejected.is_err() && recovered);
    kani::cover!(stale && !missing_member && rejected.is_err() && recovered);
    kani::cover!(!stale && !missing_member && rejected.is_err() && recovered);
    Ok(())
}

fn assert_both_queries(
    section: &ReferenceSection<'_>,
    source: Endpoint<'_>,
    targets: &[Endpoint<'_>],
) {
    assert_eq!(section.entries().len(), targets.len());
    for outcome in section.entries() {
        assert_eq!(outcome.resolution(), ResolutionStatus::VerifiedResolved);
        assert!(outcome.evidence_traceable());
    }
    assert_evidence_edges(section, source, targets);
}

fn assert_evidence_edges(
    section: &ReferenceSection<'_>,
    source: Endpoint<'_>,
    targets: &[Endpoint<'_>],
) {
    for key in KEYS {
        let mut edges = section.edges_for_evidence(key);
        for &to in targets {
            assert_eq!(
                edges.next().map(|edge| (
                    edge.from(),
                    edge.to(),
                    edge.relation(),
                    edge.provenance(),
                    edge.evidence_keys(),
                )),
                Some((source, to, "uses", EdgeSource::Model, KEYS))
            );
        }
        assert!(edges.next().is_none());
    }
    assert!(section.edges_for_evidence("c").next().is_none());
}

#[kani::proof]
#[kani::unwind(257)]
fn pinned_snapshot_rejects_an_omitted_exact_grant_and_recovers_both_peers() {
    assert_eq!(exact_grant_reload(kani::any(), kani::any()), Ok(()));
}

fn exact_grant_reload(mixed: bool, omit_left: bool) -> Result<(), CodecError> {
    let (source, left, right) = (endpoint("x")?, endpoint("y")?, endpoint("z")?);
    let observations = [
        observed_text(source, "s")?,
        observed_text(left, "v")?,
        observed_text(right, "v")?,
    ];
    let entries = observations
        .each_ref()
        .map(|observation| EndpointEvidence::new(observation, &[]));
    let left_id = ResourceId::parse(left.id()).map_err(|_| CodecError::Target)?;
    let right_id = ResourceId::parse(right.id()).map_err(|_| CodecError::Target)?;
    let expected = [None, Some(&left_id), Some(&right_id)];
    let grants = [ReferenceGrants {
        key: ReferenceGrantKey::new(source, "uses", EdgeSource::Model, &selected_text("v")?)?,
        kind_mask: 1,
        expected: if mixed {
            &expected
        } else {
            expected.get(1..).ok_or(CodecError::Bound)?
        },
    }];
    let complete = ReferenceSection::new(vec![
        resolved_text(source, left, "v")?,
        resolved_text(source, right, "v")?,
    ])?;
    let retained = if omit_left { right } else { left };
    let incomplete = ReferenceSection::new(vec![resolved_text(source, retained, "v")?])?;
    let complete = pinned_snapshot(&entries, &grants, Some(&complete))?;
    let incomplete = pinned_snapshot(&entries, &grants, Some(&incomplete))?;
    let [records, authority, _] = complete.0.frames() else {
        return Err(CodecError::Resolution);
    };
    let census_pins = [records.digest, authority.digest];
    let reload = |full| {
        let (directory, file) = if full { &complete } else { &incomplete };
        let [_, _, edges] = directory.frames() else {
            return Err(CodecError::Resolution);
        };
        ReferenceSection::decode_from_snapshot_with_grants(
            directory,
            file,
            &entries,
            &census_pins,
            &edges.digest,
        )
    };
    let targets = [left, right];
    assert_both_queries(&reload(true)?, source, &targets);
    let rejected = reload(false);
    assert_eq!(rejected, Err(CodecError::Resolution));
    let recovered = reload(true)?;
    assert_both_queries(&recovered, source, &targets);
    let recovered_after_rejection = rejected.is_err() && recovered.entries().len() == 2;
    kani::cover!(!mixed && !omit_left && recovered_after_rejection);
    kani::cover!(!mixed && omit_left && recovered_after_rejection);
    kani::cover!(mixed && !omit_left && recovered_after_rejection);
    kani::cover!(mixed && omit_left && recovered_after_rejection);
    Ok(())
}

const EXACT_COHORT_KEY: &str = "x";
const WILDCARD_COHORT_KEY: &str = "all";

#[kani::proof]
#[kani::unwind(257)]
fn pinned_wildcard_ambiguity_does_not_discharge_exact_grant() {
    let omit_exact = kani::any();
    let checked = if omit_exact {
        wildcard_cohort_reload(true)
    } else {
        wildcard_cohort_reload(false)
    };
    assert_eq!(checked, Ok(()));
    kani::cover!(!omit_exact && checked.is_ok(), "both cohorts reload");
    kani::cover!(
        omit_exact && checked.is_ok(),
        "wildcard cannot substitute for x"
    );
}

fn wildcard_cohort_reload(omit_exact: bool) -> Result<(), CodecError> {
    let [source, x, y, z] = [
        endpoint("s")?,
        endpoint("x")?,
        endpoint("y")?,
        endpoint("z")?,
    ];
    let other_x = Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "x")?;
    let observations = [
        observed_text(source, "s")?,
        observed_text(x, "v")?,
        observed_text(y, "v")?,
        observed_text(z, "v")?,
        observed_text(other_x, "v")?,
    ];
    let entries = observations
        .each_ref()
        .map(|record| EndpointEvidence::new(record, &[]));
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedRootText,
        &[],
        "v",
        &[KIND, OTHER_KIND],
    )?;
    let x_id = ResourceId::parse(x.id()).map_err(|_| CodecError::Target)?;
    let y_id = ResourceId::parse(y.id()).map_err(|_| CodecError::Target)?;
    let grants = [ReferenceGrants {
        key: ReferenceGrantKey::new(source, "uses", EdgeSource::Model, &target)?,
        kind_mask: 3,
        expected: &[None, Some(&x_id), Some(&y_id)],
    }];
    let exact = [x, other_x];
    let wildcard = [x, y, z, other_x];
    let section = wildcard_cohort_section(
        source,
        target,
        y,
        (!omit_exact).then_some(exact.as_slice()),
        &wildcard,
    )?;
    let (directory, file) = pinned_snapshot(&entries, &grants, Some(&section))?;
    let [records, authority, edges] = directory.frames() else {
        return Err(CodecError::Resolution);
    };
    let reloaded = ReferenceSection::decode_from_snapshot_with_grants(
        &directory,
        &file,
        &entries,
        &[records.digest, authority.digest],
        &edges.digest,
    );
    if omit_exact {
        assert_eq!(reloaded, Err(CodecError::Resolution));
    } else {
        assert_grant_cohorts(&reloaded?, source, y, &exact, &wildcard)?;
    }
    Ok(())
}

fn wildcard_cohort_section<'a>(
    source: Endpoint<'a>,
    target: Reference<'a>,
    unique: Endpoint<'a>,
    exact: Option<&[Endpoint<'a>]>,
    wildcard: &[Endpoint<'a>],
) -> Result<ReferenceSection<'a>, CodecError> {
    let ambiguity = |selector, candidates: &[Endpoint<'a>], key: &'a str| {
        ReferenceOutcome::ambiguous(
            source,
            &ReferenceRelation::new("uses", EdgeSource::Model),
            selector,
            candidates,
            &[key],
        )
    };
    let resolved = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("uses", EdgeSource::Model),
        target.clone(),
        unique,
        KEYS,
    )?;
    let exact = exact
        .map(|candidates| ambiguity(target.clone(), candidates, EXACT_COHORT_KEY))
        .transpose()?;
    let wildcard = ambiguity(target, wildcard, WILDCARD_COHORT_KEY)?;
    ReferenceSection::new(match exact {
        Some(exact) => vec![resolved, exact, wildcard],
        None => vec![resolved, wildcard],
    })
}

fn assert_grant_cohorts(
    section: &ReferenceSection<'_>,
    source: Endpoint<'_>,
    unique: Endpoint<'_>,
    exact: &[Endpoint<'_>],
    wildcard: &[Endpoint<'_>],
) -> Result<(), CodecError> {
    let [resolved, exact_claim, wildcard_claim] = section.entries() else {
        return Err(CodecError::Resolution);
    };
    assert_eq!(resolved.resolution(), ResolutionStatus::VerifiedResolved);
    assert!(resolved.evidence_traceable());
    assert_evidence_edges(section, source, &[unique]);
    for (claim, candidates, key) in [
        (exact_claim, exact, EXACT_COHORT_KEY),
        (wildcard_claim, wildcard, WILDCARD_COHORT_KEY),
    ] {
        assert_eq!(claim.resolution(), ResolutionStatus::VerifiedAmbiguous);
        let Resolution::Ambiguous(retained) = claim.claimed_resolution() else {
            return Err(CodecError::Resolution);
        };
        assert_eq!(retained.as_ref(), candidates);
        assert_eq!(claim.evidence_keys(), &[key]);
        assert!(!claim.evidence_traceable());
        assert!(section.edges_for_evidence(key).next().is_none());
    }
    Ok(())
}

#[kani::proof]
#[kani::unwind(257)]
fn unresolved_kind_mask_is_checked_on_both_granted_load_paths() {
    let result = unresolved_kind_mask_reload();
    assert_eq!(result, Ok(()));
    kani::cover!(result.is_ok(), "both loads accept mask 3 and reject mask 7");
}

fn unresolved_kind_mask_reload() -> Result<(), CodecError> {
    let source = endpoint("x")?;
    let other = Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "z")?;
    let observations = [observed_text(source, "s")?, observed_text(other, "v")?];
    let entries = observations
        .each_ref()
        .map(|record| EndpointEvidence::new(record, &[]));
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedRootText,
        &[],
        "v",
        &[KIND, OTHER_KIND],
    )?;
    let key = ReferenceGrantKey::new(source, "uses", EdgeSource::Model, &target)?;
    let missing = ResourceId::parse("y").map_err(|_| CodecError::Target)?;
    let expected_targets = [Some(&missing)];
    let outcome = ReferenceOutcome::unresolved(
        source,
        &ReferenceRelation::new("uses", EdgeSource::Model),
        target,
        KEYS,
    )?;
    let section = ReferenceSection::new(vec![outcome])?;

    for kind_mask in [3, 7] {
        let grants = [ReferenceGrants {
            key,
            kind_mask,
            expected: &expected_targets,
        }];
        let (directory, file) = pinned_snapshot(&entries, &grants, Some(&section))?;
        let [records, authority, edges] = directory.frames() else {
            return Err(CodecError::Resolution);
        };
        let census_pins = [records.digest, authority.digest];
        let evidence =
            EndpointEvidenceSet::new_with_grants(&entries, &directory, &file, &census_pins)?;
        let payload = directory
            .verify(SectionKind::Edges, &file)
            .map_err(|_| CodecError::Resolution)?;
        let standalone = ReferenceSection::decode_with_evidence(payload.bytes, &evidence);
        let snapshot = ReferenceSection::decode_from_snapshot_with_grants(
            &directory,
            &file,
            &entries,
            &census_pins,
            &edges.digest,
        );
        let expected = if kind_mask == 3 {
            Ok(&section)
        } else {
            Err(&CodecError::Resolution)
        };
        assert_eq!(standalone.as_ref(), expected);
        assert_eq!(snapshot.as_ref(), expected);
        if kind_mask == 3 {
            assert_unresolved_without_edges(&standalone?)?;
            assert_unresolved_without_edges(&snapshot?)?;
        }
    }
    Ok(())
}

fn assert_unresolved_without_edges(section: &ReferenceSection<'_>) -> Result<(), CodecError> {
    let [outcome] = section.entries() else {
        return Err(CodecError::Resolution);
    };
    assert_eq!(outcome.resolution(), ResolutionStatus::Unresolved);
    assert!(outcome.edge().is_none());
    assert!(!outcome.evidence_traceable());
    for key in KEYS {
        assert!(section.edges_for_evidence(key).next().is_none());
    }
    Ok(())
}

const WIRE_ONE_CANDIDATE: &[u8] = b"\x81\x84\x6c123456789012\x66global\x67a::b::c\x61y";
const WIRE_AMBIGUOUS_TWO: &[u8] = b"\x82\x84\x6c123456789012\x66global\x67a::b::c\x61y\
    \x84\x6c123456789012\x66global\x67a::b::c\x61z";
const WIRE_AMBIGUOUS_THREE: &[u8] = b"\x83\x84\x6c123456789012\x66global\x67a::b::c\x61y\
    \x84\x6c123456789012\x66global\x67a::b::c\x61z\
    \x84\x6c123456789012\x66global\x67a::b::c\x62zz";
const WIRE_AMBIGUOUS_DUPLICATE: &[u8] = b"\x82\x84\x6c123456789012\x66global\x67a::b::c\x61y\
    \x84\x6c123456789012\x66global\x67a::b::c\x61y";
const WIRE_UNRESOLVED: &[u8] = b"\x80";
const WIRE_AMBIGUOUS_OVER_LIMIT: &[u8] = b"\x98\x41\x84\x6c123456789012\x66global\x67a::b::c\x61y";

#[kani::proof]
#[kani::unwind(16)]
fn wire_decode_resolution_checks_ambiguous_candidates_through_three_and_adjacent_shapes() {
    let target = match selected_text("v") {
        Ok(target) => target,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_wire_ambiguous_candidates(&target);
    assert_wire_resolution_statuses(&target);
    assert_wire_invalid_ambiguous_shapes(&target);
}

fn assert_wire_ambiguous_candidates(target: &Reference<'_>) {
    let mut exact_decoder = Decoder::new(WIRE_AMBIGUOUS_TWO);
    let Ok(Resolution::Ambiguous(exact)) =
        super::wire::decode_resolution(&mut exact_decoder, target, STATUS_AMBIGUOUS)
    else {
        assert!(false);
        return;
    };
    assert_eq!(exact.len(), 2);
    assert_eq!(exact.first().map(|candidate| candidate.id()), Some("y"));
    assert_eq!(exact.get(1).map(|candidate| candidate.id()), Some("z"));
    assert_eq!(exact_decoder.position(), WIRE_AMBIGUOUS_TWO.len());

    let mut three_decoder = Decoder::new(WIRE_AMBIGUOUS_THREE);
    let Ok(Resolution::Ambiguous(three)) =
        super::wire::decode_resolution(&mut three_decoder, target, STATUS_AMBIGUOUS)
    else {
        assert!(false);
        return;
    };
    assert_eq!(three.len(), 3);
    assert_eq!(three.first().map(|candidate| candidate.id()), Some("y"));
    assert_eq!(three.get(1).map(|candidate| candidate.id()), Some("z"));
    assert_eq!(three.get(2).map(|candidate| candidate.id()), Some("zz"));
    assert_eq!(three_decoder.position(), WIRE_AMBIGUOUS_THREE.len());
}

fn assert_wire_resolution_statuses(target: &Reference<'_>) {
    let mut resolved_decoder = Decoder::new(WIRE_ONE_CANDIDATE);
    match super::wire::decode_resolution(&mut resolved_decoder, target, STATUS_RESOLVED) {
        Ok(Resolution::Resolved(candidate)) => assert_eq!(candidate.id(), "y"),
        _ => assert!(false),
    }
    assert_eq!(resolved_decoder.position(), WIRE_ONE_CANDIDATE.len());

    let mut unresolved_decoder = Decoder::new(WIRE_UNRESOLVED);
    assert_eq!(
        super::wire::decode_resolution(&mut unresolved_decoder, target, super::STATUS_UNRESOLVED,),
        Ok(Resolution::Unresolved),
    );
    assert_eq!(unresolved_decoder.position(), WIRE_UNRESOLVED.len());
}

fn assert_wire_invalid_ambiguous_shapes(target: &Reference<'_>) {
    let mut adjacent_count_decoder = Decoder::new(WIRE_ONE_CANDIDATE);
    assert_eq!(
        super::wire::decode_resolution(&mut adjacent_count_decoder, target, STATUS_AMBIGUOUS),
        Err(CodecError::Resolution),
    );

    let mut over_limit_decoder = Decoder::new(WIRE_AMBIGUOUS_OVER_LIMIT);
    assert_eq!(
        super::wire::decode_resolution(&mut over_limit_decoder, target, STATUS_AMBIGUOUS),
        Err(CodecError::Resolution),
    );
    assert_eq!(over_limit_decoder.position(), 2);

    let mut resolved_status_decoder = Decoder::new(WIRE_AMBIGUOUS_TWO);
    assert_eq!(
        super::wire::decode_resolution(&mut resolved_status_decoder, target, STATUS_RESOLVED),
        Err(CodecError::Resolution),
    );
    let mut unresolved_status_decoder = Decoder::new(WIRE_AMBIGUOUS_TWO);
    assert_eq!(
        super::wire::decode_resolution(
            &mut unresolved_status_decoder,
            target,
            super::STATUS_UNRESOLVED,
        ),
        Err(CodecError::Resolution),
    );

    let mut duplicate_decoder = Decoder::new(WIRE_AMBIGUOUS_DUPLICATE);
    assert_eq!(
        super::wire::decode_resolution(&mut duplicate_decoder, target, STATUS_AMBIGUOUS),
        Err(CodecError::Resolution),
    );
}

#[kani::proof]
#[kani::unwind(257)]
fn committed_ambiguity_rejects_adjacent_and_invalid_claims() {
    assert_eq!(ambiguity_reload(kani::any::<u8>() & 7, false), Ok(()));
}

#[kani::proof]
#[kani::unwind(257)]
fn pinned_wildcard_ambiguity_rejects_adjacent_and_invalid_claims() {
    assert_eq!(ambiguity_reload(kani::any::<u8>() & 7, true), Ok(()));
}

fn ambiguity_reload(case: u8, pinned: bool) -> Result<(), CodecError> {
    let (source, left, right) = (endpoint("x")?, endpoint("y")?, endpoint("z")?);
    let records = [
        observed_text(source, "s")?,
        observed_text(left, "v")?,
        observed_text(right, "v")?,
    ];
    let entries = records
        .each_ref()
        .map(|record| EndpointEvidence::new(record, &[]));
    let target = selected_text("v")?;
    let (directory, file) = if pinned {
        let key = ReferenceGrantKey::new(source, "uses", EdgeSource::Model, &target)?;
        pinned_snapshot(
            &entries,
            &[ReferenceGrants {
                key,
                kind_mask: 1,
                expected: &[None],
            }],
            None,
        )?
    } else {
        committed_records(&entries)?
    };
    let [records, authority] = directory.frames() else {
        return Err(CodecError::Resolution);
    };
    let pins = [records.digest, authority.digest];
    let subset = entries.get(..2).ok_or(CodecError::Bound)?;
    let load = |complete| {
        let rows = if complete { entries.as_slice() } else { subset };
        if pinned {
            EndpointEvidenceSet::new_with_grants(rows, &directory, &file, &pins)
        } else {
            EndpointEvidenceSet::new(rows, &directory, &file)
        }
    };
    assert!(matches!(load(false), Err(CodecError::Resolution)));
    let evidence = load(true)?;
    let wire = if case == 0 {
        ReferenceOutcome::ambiguous_with_evidence(
            source,
            &ReferenceRelation::new("uses", EdgeSource::Model),
            target,
            &[left, right],
            &(&evidence, KEYS),
        )?
        .encode_to_vec()?
    } else {
        invalid_candidate_claim(case, source, left, right)?
    };
    check_ambiguity_claim(case, left, right, &wire, &evidence)
}

fn pinned_snapshot(
    entries: &[EndpointEvidence<'_>],
    grants: &[ReferenceGrants<'_>],
    edges: Option<&ReferenceSection<'_>>,
) -> Result<(SectionDirectory, Vec<u8>), CodecError> {
    const PAYLOAD_OFFSET: usize = 144;
    let mut file = vec![0; PAYLOAD_OFFSET];
    EndpointEvidenceSet::encode_records_with_grants(
        entries,
        RecordOutcome::Complete,
        grants,
        &mut Encoder::new(&mut file),
    )?;
    let to_u64 = |value| u64::try_from(value).map_err(|_| CodecError::Bound);
    let frame = |kind, count, start, file: &[u8]| -> Result<SectionFrame, CodecError> {
        let bytes = file.get(start..).ok_or(CodecError::Bound)?;
        Ok(SectionFrame {
            kind,
            count,
            version: VERSION,
            codec: SectionCodec::Cbor,
            offset: to_u64(start)?,
            length: to_u64(bytes.len())?,
            digest: Sha256::digest(bytes).into(),
        })
    };
    let count = u32::try_from(entries.len()).map_err(|_| CodecError::Bound)?;
    let mut frames = Vec::with_capacity(3);
    frames.push(frame(SectionKind::Records, count, PAYLOAD_OFFSET, &file)?);
    let offset = file.len();
    let mut authority_bytes = current_authority(entries)?
        .encode()
        .map_err(|_| CodecError::Encode)?;
    file.append(&mut authority_bytes);
    frames.push(frame(SectionKind::Authority, 1, offset, &file)?);
    let mut required = 0x60;
    if let Some(edges) = edges {
        let offset = file.len();
        edges.encode(&mut Encoder::new(&mut file))?;
        let count = u32::try_from(edges.entries().len()).map_err(|_| CodecError::Bound)?;
        frames.push(frame(SectionKind::Edges, count, offset, &file)?);
        required |= 0x10;
    }
    let directory = SectionDirectory::build(required, frames, to_u64(file.len())?)
        .map_err(|_| CodecError::Resolution)?;
    let header = directory.encode().map_err(|_| CodecError::Encode)?;
    file.get_mut(..header.len())
        .ok_or(CodecError::Bound)?
        .copy_from_slice(&header);
    Ok((directory, file))
}

fn check_ambiguity_claim(
    case: u8,
    left: Endpoint<'_>,
    right: Endpoint<'_>,
    wire: &[u8],
    evidence: &EndpointEvidenceSet<'_>,
) -> Result<(), CodecError> {
    let result = ReferenceOutcome::decode_with_evidence(wire, evidence);
    if case == 0 {
        let outcome = result?;
        let Resolution::Ambiguous(candidates) = outcome.claimed_resolution() else {
            return Err(CodecError::Resolution);
        };
        assert_eq!(outcome.resolution(), ResolutionStatus::VerifiedAmbiguous);
        assert_eq!(candidates.as_ref(), &[left, right]);
        assert_eq!(outcome.evidence_keys(), KEYS);
        assert_no_projection(&outcome);
        kani::cover!(outcome.edge().is_none());
    } else {
        let unchecked = ReferenceOutcome::decode(wire);
        if matches!(case, 2 | 4 | 6) {
            let claim = unchecked?;
            assert_eq!(claim.resolution(), ResolutionStatus::UnverifiedClaim);
            assert_no_projection(&claim);
        } else {
            assert_eq!(unchecked, Err(CodecError::Resolution));
        }
        assert_eq!(result, Err(CodecError::Resolution));
        kani::cover!(case == 1 && result.is_err());
        kani::cover!(case == 2 && result.is_err());
        kani::cover!(case == 3 && result.is_err());
        kani::cover!(case == 4 && result.is_err());
        kani::cover!(case == 5 && result.is_err());
        kani::cover!(case == 6 && result.is_err());
        kani::cover!(case == 7 && result.is_err());
    }
    Ok(())
}

fn invalid_candidate_claim(
    case: u8,
    source: Endpoint<'_>,
    left: Endpoint<'_>,
    right: Endpoint<'_>,
) -> Result<Vec<u8>, CodecError> {
    let (status, declared, candidates) = match case {
        1 => (STATUS_AMBIGUOUS, 1, [Some(left), None, None]),
        2 => (STATUS_RESOLVED, 1, [Some(left), None, None]),
        3 => (STATUS_AMBIGUOUS, 2, [Some(left), Some(left), None]),
        4 => (STATUS_AMBIGUOUS, 2, [Some(source), Some(left), None]),
        5 => (STATUS_AMBIGUOUS, 2, [Some(right), Some(left), None]),
        6 => (
            STATUS_AMBIGUOUS,
            3,
            [Some(left), Some(right), Some(endpoint("zz")?)],
        ),
        _ => (4, 2, [Some(left), Some(right), None]),
    };
    let mut encoder = Encoder::new(Vec::new());
    encoder
        .array(8)
        .and_then(|encoder| encoder.u8(VERSION))
        .and_then(|encoder| encoder.u8(status))
        .map_err(|_| CodecError::Encode)?;
    super::write_endpoint(&mut encoder, &source)?;
    encoder
        .str("uses")
        .and_then(|encoder| encoder.u8(super::provenance_code(EdgeSource::Model)))
        .map_err(|_| CodecError::Encode)?;
    super::write_reference(&mut encoder, &selected_text("v")?)?;
    encoder.array(declared).map_err(|_| CodecError::Encode)?;
    for candidate in candidates.into_iter().flatten() {
        super::write_endpoint(&mut encoder, &candidate)?;
    }
    encoder
        .array(2)
        .and_then(|encoder| encoder.str("a"))
        .and_then(|encoder| encoder.str("b"))
        .map_err(|_| CodecError::Encode)?;
    Ok(encoder.into_writer())
}

fn assert_no_projection(outcome: &ReferenceOutcome<'_>) {
    assert!(outcome.edge().is_none());
    for key in KEYS {
        assert!(outcome.edge_matching(Some(key)).is_none());
    }
}

#[kani::proof]
#[kani::unwind(257)]
fn contradictory_same_path_terms_cannot_resolve_or_project() {
    assert_eq!(compound_resolution(kani::any(), kani::any()), Ok(()));
}

fn compound_resolution(same_path: bool, conflicting: bool) -> Result<(), CodecError> {
    let source = endpoint("x")?;
    let left = endpoint("y")?;
    let right = endpoint("z")?;
    let second = if conflicting { "w" } else { "v" };
    let source_record = observed_text(source, "s")?;
    let left_record = observed_fields(left)?;
    let right_record = observed_fields(right)?;
    let entries = [
        EndpointEvidence::new(&source_record, &[]),
        EndpointEvidence::new(&left_record, &[]),
        EndpointEvidence::new(&right_record, &[]),
    ];
    let field = match (same_path, conflicting) {
        (true, _) => 101,
        (false, false) => 102,
        (false, true) => 103,
    };
    let component = ReferenceTerm::new(RelationTargetMode::SelectedFields, &[field], second)?;
    let canonical = ReferenceTerm::new(RelationTargetMode::CanonicalId, &[], left.id())?;
    let rejected = same_path && conflicting;
    let (directory, file) = committed_records(&entries)?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let unique = compound_target(vec![component.clone(), canonical])?;
    check_compound_resolved(source, unique, left, &evidence, rejected)?;
    let target = compound_target(vec![component])?;
    check_compound_ambiguous(source, target.clone(), &[left, right], &evidence, rejected)?;

    let unresolved = ReferenceOutcome::unresolved(
        source,
        &ReferenceRelation::new("uses", EdgeSource::Model),
        target,
        KEYS,
    )?;
    let wire = unresolved.encode_to_vec()?;
    let decoded = ReferenceOutcome::decode_with_evidence(&wire, &evidence)?;
    assert_eq!(decoded, unresolved);
    assert_eq!(decoded.resolution(), ResolutionStatus::Unresolved);
    assert_eq!(decoded.evidence_keys(), KEYS);
    let [term] = decoded.target().components() else {
        return Err(CodecError::Target);
    };
    assert_eq!(term.mode(), RelationTargetMode::SelectedFields);
    assert_eq!(term.path(), &[field]);
    assert_eq!(term.value(), second);
    assert_no_projection(&decoded);
    kani::cover!(rejected && decoded.edge().is_none());
    kani::cover!(same_path && !conflicting);
    kani::cover!(!same_path && conflicting);
    kani::cover!(!same_path && !conflicting);
    Ok(())
}

fn compound_target(terms: Vec<ReferenceTerm<'static>>) -> Result<Reference<'static>, CodecError> {
    Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedFields,
        &[101],
        "v",
        &[KIND],
    )?
    .with_components(terms)
}

fn check_compound_resolved(
    source: Endpoint<'_>,
    target: Reference<'_>,
    to: Endpoint<'_>,
    evidence: &EndpointEvidenceSet<'_>,
    rejected: bool,
) -> Result<(), CodecError> {
    let result = ReferenceOutcome::resolved_with_evidence(
        source,
        &ReferenceRelation::new("uses", EdgeSource::Model),
        target,
        to,
        &(evidence, KEYS),
    );
    if rejected {
        assert_eq!(result, Err(CodecError::Resolution));
        return Ok(());
    }
    let outcome = result?;
    for key in KEYS {
        assert_eq!(
            outcome.edge_matching(Some(key)).map(|edge| edge.to()),
            Some(to)
        );
    }
    let wire = outcome.encode_to_vec()?;
    let unverified = ReferenceOutcome::decode(&wire)?;
    assert_eq!(unverified, outcome);
    assert_no_projection(&unverified);
    let decoded = ReferenceOutcome::decode_with_evidence(&wire, evidence)?;
    assert_eq!(decoded, outcome);
    for key in KEYS {
        assert_eq!(
            decoded.edge_matching(Some(key)).map(|edge| edge.to()),
            Some(to)
        );
    }
    kani::cover!(decoded.edge().is_some());
    Ok(())
}

fn check_compound_ambiguous(
    source: Endpoint<'_>,
    target: Reference<'_>,
    candidates: &[Endpoint<'_>],
    evidence: &EndpointEvidenceSet<'_>,
    rejected: bool,
) -> Result<(), CodecError> {
    let result = ReferenceOutcome::ambiguous_with_evidence(
        source,
        &ReferenceRelation::new("uses", EdgeSource::Model),
        target,
        candidates,
        &(evidence, KEYS),
    );
    if rejected {
        assert_eq!(result, Err(CodecError::Resolution));
        return Ok(());
    }
    let outcome = result?;
    assert_no_projection(&outcome);
    let wire = outcome.encode_to_vec()?;
    let decoded = ReferenceOutcome::decode_with_evidence(&wire, evidence)?;
    assert_eq!(decoded, outcome);
    assert_no_projection(&decoded);
    kani::cover!(decoded.edge().is_none());
    Ok(())
}

#[kani::proof]
#[kani::unwind(257)]
fn canonical_target_rejects_the_wrong_endpoint() {
    assert_eq!(canonical_resolution(kani::any()), Ok(()));
}

fn canonical_resolution(broken: bool) -> Result<(), CodecError> {
    let source = endpoint("x")?;
    let observation = observed_text(source, "s")?;
    let entries = [EndpointEvidence::new(&observation, &[])];
    let (directory, file) = committed_records(&entries)?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::CanonicalId,
        &[],
        if broken { "y" } else { "x" },
        &[KIND],
    )?;
    let result = ReferenceOutcome::resolved_with_evidence(
        source,
        &ReferenceRelation::new("uses", EdgeSource::Model),
        target,
        source,
        &(&evidence, KEYS),
    );
    if broken {
        assert_eq!(result, Err(CodecError::Resolution));
        kani::cover!(result.is_err());
    } else {
        let outcome = result?;
        let edge = outcome.edge().map(|edge| (edge.from(), edge.to()));
        assert_eq!(edge, Some((source, source)));
        kani::cover!(edge.is_some());
    }
    Ok(())
}

#[kani::proof]
#[kani::unwind(257)]
fn committed_context_bytes_are_bound_to_their_owner_authority() {
    assert_eq!(context_authority_binding(), Ok(()));
}

fn context_authority_binding() -> Result<(), CodecError> {
    let source = endpoint("x")?;
    let to = endpoint("y")?;
    let foreign = endpoint("z")?;
    let source_record = observed_text(source, "source")?;
    let target_record = observed_text(to, "target")?;
    let target_context_record = observe(to, bound_context_bytes("namespace", "target")?)?;
    let foreign_context_record = observe(foreign, bound_context_bytes("namespace", "foreign")?)?;
    let target_context = BoundContext::new(&target_context_record)?;
    let contexts = [target_context];
    let entries = [
        EndpointEvidence::new(&source_record, &[]),
        EndpointEvidence::new(&target_record, &contexts),
        EndpointEvidence::new(&foreign_context_record, &[]),
    ];
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::BoundContextRootText,
        &[],
        "namespace",
        &[KIND],
    )?;
    let outcome = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("uses", EdgeSource::Model),
        target,
        to,
        KEYS,
    )?;
    let edges = ReferenceSection::new(vec![outcome])?;
    let authority = current_authority(&entries)?;
    let (directory, file) = committed_snapshot(&entries, &authority, Some(&edges))?;
    let loaded = ReferenceSection::decode_from_snapshot(&directory, &file, &entries)?;
    assert_both_queries(&loaded, source, &[to]);
    reject_foreign_context(
        &source_record,
        &target_record,
        &foreign_context_record,
        &directory,
        &file,
    )?;

    let indeterminate_entries = [
        EndpointEvidence::new(&source_record, &[]),
        EndpointEvidence::new(&target_record, &contexts),
        EndpointEvidence::unknown_context(&foreign_context_record),
    ];
    let (indeterminate_directory, indeterminate_file) =
        committed_snapshot(&indeterminate_entries, &authority, Some(&edges))?;
    let indeterminate = ReferenceSection::decode_from_snapshot(
        &indeterminate_directory,
        &indeterminate_file,
        &indeterminate_entries,
    );
    assert_eq!(indeterminate, Err(CodecError::Resolution));
    let retried = ReferenceSection::decode_from_snapshot(&directory, &file, &entries)?;
    assert_both_queries(&retried, source, &[to]);
    kani::cover!(indeterminate.is_err() && retried.edges_for_evidence("a").next().is_some());
    Ok(())
}

fn reject_foreign_context(
    source: &Observation,
    target: &Observation,
    foreign: &Observation,
    directory: &SectionDirectory,
    file: &[u8],
) -> Result<(), CodecError> {
    let context = BoundContext::new(foreign)?;
    assert_eq!(context.owner, foreign.key());
    assert_ne!(context.owner, target.key());
    let entries = [
        EndpointEvidence::new(source, &[]),
        EndpointEvidence::new(target, std::slice::from_ref(&context)),
        EndpointEvidence::new(foreign, &[]),
    ];
    let encoded = EndpointEvidenceSet::encode_records(
        &entries,
        RecordOutcome::Complete,
        &mut Encoder::new(Vec::new()),
    );
    let rejected = ReferenceSection::decode_from_snapshot(directory, file, &entries);
    assert_eq!(encoded, Err(CodecError::Resolution));
    assert_eq!(rejected, Err(CodecError::Resolution));
    kani::cover!(encoded.is_err() && rejected.is_err());
    Ok(())
}

fn bound_context_bytes(value: &str, origin: &str) -> Result<Vec<u8>, CodecError> {
    let mut encoder = Encoder::new(Vec::new());
    encoder
        .map(2)
        .and_then(|encoder| encoder.str(SCALAR_ITEM_NAME))
        .and_then(|encoder| encoder.str(value))
        .and_then(|encoder| encoder.str("origin"))
        .and_then(|encoder| encoder.str(origin))
        .map_err(|_| CodecError::Encode)?;
    Ok(encoder.into_writer())
}

#[kani::proof]
#[kani::unwind(257)]
fn equal_logical_edge_keys_cannot_mix_authority_generations() {
    assert_eq!(equal_edge_keys_authority_binding(kani::any()), Ok(()));
}

fn equal_edge_keys_authority_binding(changed_generation: bool) -> Result<(), CodecError> {
    let source = endpoint("x")?;
    let to = endpoint("y")?;
    let source_record = observed_text(source, "s")?;
    let updated_source = observed_text(source, "u")?;
    let target_record = observed_text(to, "v")?;
    let entries = [&source_record, &target_record].map(|obs| EndpointEvidence::new(obs, &[]));
    let mut authority = current_authority(&entries)?;
    let (first_directory, first_file) = committed_snapshot(&entries, &authority, None)?;
    let [scope] = authority.scopes.as_mut_slice() else {
        return Err(CodecError::Resolution);
    };
    let second_entries = if changed_generation {
        scope.sweeps.iter_mut().for_each(|sweep| {
            sweep.generation = 2;
            sweep.authority_generation = 2;
        });
        entries
    } else {
        [&updated_source, &target_record].map(|obs| EndpointEvidence::new(obs, &[]))
    };
    let (second_directory, second_file) = committed_snapshot(&second_entries, &authority, None)?;
    let first_authority = EndpointEvidenceSet::new(&entries, &first_directory, &first_file)?;
    let second_authority =
        EndpointEvidenceSet::new(&second_entries, &second_directory, &second_file)?;
    let resolve = |evidence: &EndpointEvidenceSet<'_>| {
        ReferenceOutcome::resolved_with_evidence(
            source,
            &ReferenceRelation::new("uses", EdgeSource::Model),
            selected_text("v")?,
            to,
            &(evidence, KEYS),
        )
    };
    let first = resolve(&first_authority)?;
    let second = resolve(&second_authority)?;
    for key in KEYS {
        let edge = first.edge_matching(Some(key));
        assert_eq!(edge, second.edge_matching(Some(key)));
        assert_eq!(
            edge.map(|edge| (edge.from(), edge.to(), edge.evidence_keys())),
            Some((source, to, KEYS))
        );
    }
    let mixed_authority = ReferenceSection::new(vec![first, second]);
    assert_eq!(mixed_authority, Err(CodecError::Resolution));
    kani::cover!(changed_generation && mixed_authority.is_err());
    kani::cover!(!changed_generation && mixed_authority.is_err());
    Ok(())
}

#[kani::proof]
#[kani::unwind(16)]
fn non_digit_account_reaches_endpoint_error_through_production_account_reader() {
    let byte: u8 = kani::any();
    kani::assume(byte.is_ascii() && !byte.is_ascii_digit());
    let mut raw = *b"123456789012";
    raw[0] = byte;
    let Ok(account) = std::str::from_utf8(&raw) else {
        assert!(false);
        return;
    };
    let rejected = matches!(
        super::AccountId::parse(account),
        Err(InventoryError::Account)
    );
    assert!(rejected);
    assert!(matches!(
        super::Endpoint::new(account, "us-east-1", "a::b::c", "x"),
        Err(super::CodecError::Endpoint)
    ));
    kani::cover!(byte == b'/' && rejected);
    kani::cover!(byte == b':' && rejected);
    kani::cover!(byte == b'X' && rejected);
    kani::cover!(byte == 0x7f && rejected);
}

#[kani::proof]
#[kani::unwind(16)]
fn non_digit_account_in_complete_outcome_is_an_endpoint_error() {
    const DAMAGED: [u8; super::RESOLVED_WIRE.len()] = {
        let mut bytes = [0; super::RESOLVED_WIRE.len()];
        bytes.copy_from_slice(super::RESOLVED_WIRE);
        bytes[5] = b'/';
        bytes
    };
    let rejected = matches!(
        super::ReferenceOutcome::decode(&DAMAGED),
        Err(super::CodecError::Endpoint)
    );
    assert!(rejected);
    kani::cover!(rejected);
}

#[kani::proof]
#[kani::unwind(8)]
fn path_candidate_and_evidence_bounds_reject_adjacent_values() {
    let mode: u8 = kani::any();
    let length: usize = kani::any();
    let path_ok = path_admitted(mode, length);
    assert!(
        path_ok
            == (((mode == 0 || mode == 2) && length >= 1 && length <= 8)
                || ((mode == 1 || mode == 3 || mode == 4) && length == 0))
    );
    kani::cover!(path_ok && mode == 0 && length == 1);
    kani::cover!(path_ok && mode == 0 && length == 8);
    kani::cover!(!path_ok && mode == 0 && length == 9);
    kani::cover!(path_ok && mode == 4 && length == 0);
    kani::cover!(!path_ok && mode == 4 && length == 1);
    kani::cover!(!path_ok && mode == 5 && length == 0);
    kani::cover!(!path_ok && mode == 255 && length == 8);

    let count: usize = kani::any();
    let ordered: bool = kani::any();
    let primary: bool = kani::any();
    let kinds_ok = candidate_kind_admitted(count, ordered, primary);
    assert!(kinds_ok == (count >= 1 && count <= MAX_CANDIDATES && ordered && primary));
    kani::cover!(kinds_ok && count == 1 && ordered && primary);
    kani::cover!(kinds_ok && count == MAX_CANDIDATES && ordered && primary);
    kani::cover!(!kinds_ok && count == 0 && ordered && primary);
    kani::cover!(!kinds_ok && count == 65 && ordered && primary);
    kani::cover!(!kinds_ok && count == 1 && !ordered && primary);
    kani::cover!(!kinds_ok && count == 1 && ordered && !primary);
    kani::cover!(!kinds_ok && count == 255 && ordered && primary);

    let keys_ok = evidence_admitted(count, ordered);
    assert!(keys_ok == (count >= 1 && count <= MAX_EVIDENCE_KEYS && ordered));
    kani::cover!(keys_ok && count == 1 && ordered);
    kani::cover!(keys_ok && count == MAX_EVIDENCE_KEYS && ordered);
    kani::cover!(!keys_ok && count == 0 && ordered);
    kani::cover!(!keys_ok && count == 65 && ordered);
    kani::cover!(!keys_ok && count == 1 && !ordered);
    kani::cover!(!keys_ok && count == 255 && ordered);
}
