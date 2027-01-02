use super::*;
use crate::snapshot::s01::{SectionCodec, SectionFrame};
use crate::snapshot::s05::census;
use crate::snapshot::s05::{ReferenceRelation, ReferenceScope};
use inventory_core::record::{Exclusions, scalar_record};
use sha2::{Digest, Sha256};

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "Fixture::Example::Record";
const OTHER: &str = "Fixture::Other::Record";
const RELATION: &str = "selects";
const SOURCE: EdgeSource = EdgeSource::ReviewedRule;
const KEYS: [&str; 2] = ["a", "b"];

struct Fixture([Observation; 3]);

type TestError = Box<dyn std::error::Error>;

impl Fixture {
    fn new() -> Result<Self, TestError> {
        Ok(Self([
            observe("a", "source")?,
            observe("b", "match")?,
            observe("c", "match")?,
        ]))
    }

    fn entries(&self) -> [EndpointEvidence<'_>; 3] {
        self.0
            .each_ref()
            .map(|entry| EndpointEvidence::new(entry, &[]))
    }
}

fn target() -> Result<Reference<'static>, CodecError> {
    Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedRootText,
        &[],
        "match",
        &[KIND],
    )
}

fn observe(id: &str, text: &str) -> Result<Observation, TestError> {
    observe_in_kind(KIND, id, text)
}

fn observe_in_kind(kind: &str, id: &str, text: &str) -> Result<Observation, TestError> {
    Ok(Observation::new(
        Endpoint::new(ACCOUNT, REGION, kind, id)?.resource_key()?,
        scalar_record(ValueRef::Text(text))?,
        &Exclusions::none(),
        None,
    )?)
}

struct Snapshot {
    directory: SectionDirectory,
    file: Vec<u8>,
    census_digests: [[u8; 32]; 2],
    edges_digest: [u8; 32],
}

impl Snapshot {
    fn evidence<'a>(
        &'a self,
        entries: &'a [EndpointEvidence<'a>],
    ) -> Result<EndpointEvidenceSet<'a>, CodecError> {
        EndpointEvidenceSet::new_with_grants(
            entries,
            &self.directory,
            &self.file,
            &self.census_digests,
        )
    }

    fn reload(&self, entries: &[EndpointEvidence<'_>]) -> Result<ReferenceSection<'_>, CodecError> {
        ReferenceSection::decode_from_snapshot_with_grants(
            &self.directory,
            &self.file,
            entries,
            &self.census_digests,
            &self.edges_digest,
        )
    }
}

fn snapshot(
    entries: &[EndpointEvidence<'_>],
    grants: &[ReferenceGrants<'_>],
    claims: Vec<ReferenceOutcome<'_>>,
) -> Result<Snapshot, TestError> {
    let header_size = 256;
    let mut file = vec![0; header_size];
    EndpointEvidenceSet::encode_records_with_grants(
        entries,
        RecordOutcome::Complete,
        grants,
        &mut Encoder::new(&mut file),
    )?;
    let record_count = u32::try_from(entries.len())?;
    let records = frame(SectionKind::Records, record_count, header_size, &file)?;
    let authority = census::complete(record_count, 1);
    let offset = file.len();
    file.extend_from_slice(&authority.encode()?);
    let resolved_authority = frame(SectionKind::Authority, 1, offset, &file)?;
    let next_offset = file.len();
    let section = ReferenceSection::new(claims)?;
    section.encode(&mut Encoder::new(&mut file))?;
    let edges = frame(
        SectionKind::Edges,
        u32::try_from(section.entries().len())?,
        next_offset,
        &file,
    )?;
    let census_digests = [records.digest, resolved_authority.digest];
    let directory = SectionDirectory::build(
        0x70,
        vec![records, resolved_authority, edges],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or(CodecError::Bound)?
        .copy_from_slice(&header);
    Ok(Snapshot {
        directory,
        file,
        census_digests,
        edges_digest: edges.digest,
    })
}

fn frame(
    kind: SectionKind,
    count: u32,
    offset: usize,
    file: &[u8],
) -> Result<SectionFrame, TestError> {
    let bytes = file.get(offset..).ok_or(CodecError::Bound)?;
    Ok(SectionFrame {
        kind,
        count,
        offset: u64::try_from(offset)?,
        length: u64::try_from(bytes.len())?,
        version: VERSION,
        codec: SectionCodec::Cbor,
        digest: Sha256::digest(bytes).into(),
    })
}

#[test]
fn exact_grant_verifies_only_the_pinned_id_when_both_match() -> Result<(), TestError> {
    let fixture = Fixture::new()?;
    let entries @ [a, b, c] = fixture.entries();
    let (inner_a, inner_b, inner_c) = (a.endpoint(), b.endpoint(), c.endpoint());
    let target = target()?;
    let key = ReferenceGrantKey::new(inner_a, RELATION, SOURCE, &target)?;
    let b_id = ResourceId::parse(inner_b.id())?;
    let c_id = ResourceId::parse(inner_c.id())?;
    let selected = |to| {
        ReferenceOutcome::resolved(
            inner_a,
            &ReferenceRelation::new(RELATION, SOURCE),
            target.clone(),
            to,
            &KEYS,
        )
    };
    let valid = snapshot(
        &entries,
        &[ReferenceGrants {
            key,
            kind_mask: 1,
            expected: &[Some(&b_id)],
        }],
        vec![selected(inner_b)?],
    )?;
    let evidence = valid.evidence(&entries)?;
    assert!(EndpointEvidenceSet::new(&entries, &valid.directory, &valid.file).is_err());
    let reloaded = valid.reload(&entries)?;
    for current_key in KEYS {
        let mut edges = reloaded.edges_for_evidence(current_key);
        let edge = edges.next().ok_or(CodecError::Resolution)?;
        assert_eq!(
            (
                edge.from(),
                edge.to(),
                edge.relation(),
                edge.provenance(),
                edge.evidence_keys(),
            ),
            (inner_a, inner_b, RELATION, SOURCE, KEYS.as_slice()),
        );
        assert!(edges.next().is_none());
    }
    assert_eq!(
        ReferenceOutcome::decode_with_evidence(&selected(inner_c)?.encode_to_vec()?, &evidence),
        Err(CodecError::Resolution),
    );
    let other_relation = ReferenceOutcome::resolved(
        inner_a,
        &ReferenceRelation::new("other", SOURCE),
        target.clone(),
        inner_b,
        &KEYS,
    )?
    .encode_to_vec()?;
    assert_eq!(
        ReferenceOutcome::decode_with_evidence(&other_relation, &evidence),
        Err(CodecError::Resolution),
    );
    let edited = snapshot(
        &entries,
        &[ReferenceGrants {
            key,
            kind_mask: 1,
            expected: &[Some(&c_id)],
        }],
        vec![selected(inner_c)?],
    )?;
    assert_eq!(
        ReferenceSection::decode_from_snapshot_with_grants(
            &edited.directory,
            &edited.file,
            &entries,
            &valid.census_digests,
            &edited.edges_digest,
        ),
        Err(CodecError::Resolution),
    );
    assert_eq!(valid.reload(&entries)?, reloaded);
    Ok(())
}

#[test]
fn distinct_exact_grants_each_contribute_a_resolved_edge() -> Result<(), TestError> {
    let fixture = Fixture::new()?;
    let entries @ [a, b, c] = fixture.entries();
    let (inner_a, inner_b, inner_c) = (a.endpoint(), b.endpoint(), c.endpoint());
    let target = target()?;
    let key = ReferenceGrantKey::new(inner_a, RELATION, SOURCE, &target)?;
    let b_id = ResourceId::parse(inner_b.id())?;
    let c_id = ResourceId::parse(inner_c.id())?;
    let claims = [inner_b, inner_c]
        .into_iter()
        .map(|to| {
            ReferenceOutcome::resolved(
                inner_a,
                &ReferenceRelation::new(RELATION, SOURCE),
                target.clone(),
                to,
                &KEYS,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let snapshot = snapshot(
        &entries,
        &[ReferenceGrants {
            key,
            kind_mask: 1,
            expected: &[Some(&b_id), Some(&c_id)],
        }],
        claims,
    )?;
    let reloaded = snapshot.reload(&entries)?;
    assert!(
        reloaded
            .edges_for_evidence("a")
            .map(|edge| edge.to())
            .eq([inner_b, inner_c])
    );
    let ambiguous = ReferenceOutcome::ambiguous(
        inner_a,
        &ReferenceRelation::new(RELATION, SOURCE),
        target,
        &[inner_b, inner_c],
        &KEYS,
    )?
    .encode_to_vec()?;
    assert_eq!(
        ReferenceOutcome::decode_with_evidence(&ambiguous, &snapshot.evidence(&entries)?),
        Err(CodecError::Resolution),
    );
    Ok(())
}

#[test]
fn no_grant_preserves_ambiguity_without_verifying_a_resolved_claim() -> Result<(), TestError> {
    let fixture = Fixture::new()?;
    let entries @ [a, b, c] = fixture.entries();
    let (inner_a, inner_b, inner_c) = (a.endpoint(), b.endpoint(), c.endpoint());
    let target = target()?;
    let key = ReferenceGrantKey::new(inner_a, RELATION, SOURCE, &target)?;
    let claim = ReferenceOutcome::ambiguous(
        inner_a,
        &ReferenceRelation::new(RELATION, SOURCE),
        target,
        &[inner_b, inner_c],
        &KEYS,
    )?;
    let granted = snapshot(
        &entries,
        &[ReferenceGrants {
            key,
            kind_mask: 1,
            expected: &[None],
        }],
        vec![claim.clone()],
    )?;
    let verified = granted.reload(&entries)?;
    let [inner_verified] = verified.entries() else {
        return Err(CodecError::Resolution.into());
    };
    assert_eq!(
        inner_verified.resolution(),
        ResolutionStatus::VerifiedAmbiguous
    );
    assert!(inner_verified.edge().is_none());
    let valid = snapshot(&entries, &[], vec![claim])?;
    let evidence = valid.evidence(&entries)?;
    let reloaded = valid.reload(&entries)?;
    let [outcome] = reloaded.entries() else {
        return Err(CodecError::Resolution.into());
    };
    let ambiguous: Resolution<'_> = Resolution::Ambiguous(Box::new([inner_b, inner_c]));
    assert_eq!(outcome.claimed_resolution(), &ambiguous);
    assert_eq!(outcome.resolution(), ResolutionStatus::UnverifiedClaim);
    assert!(outcome.edge().is_none());
    let canonical = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::CanonicalId,
        &[],
        inner_b.id(),
        &[KIND],
    )?;
    let singleton = ReferenceOutcome::resolved(
        inner_a,
        &ReferenceRelation::new(RELATION, SOURCE),
        canonical,
        inner_b,
        &KEYS,
    )?
    .encode_to_vec()?;
    assert_eq!(
        ReferenceOutcome::decode_with_evidence(&singleton, &evidence),
        Err(CodecError::Resolution),
    );
    Ok(())
}

#[test]
fn exact_id_requires_a_selector_match_and_uniqueness_across_admitted_kinds() -> Result<(), TestError>
{
    let observation = observe_in_kind(OTHER, "b", "match")?;
    let fixture = Fixture::new()?;
    let [a, b, c] = fixture.entries();
    let extra = EndpointEvidence::new(&observation, &[]);
    let another = extra.endpoint();
    let entries = [a, b, c, extra];
    let (from, to) = (a.endpoint(), b.endpoint());
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedRootText,
        &[],
        "match",
        &[KIND, OTHER],
    )?;
    let key = ReferenceGrantKey::new(from, RELATION, SOURCE, &target)?;
    let id = ResourceId::parse(to.id())?;
    let nonmatch = ResourceId::parse(from.id())?;
    for (mask, pinned_id, claim, expected) in [
        (1, &id, to, Some(to)),
        (3, &id, to, None),
        (1, &nonmatch, from, None),
        (1, &id, to, Some(to)),
    ] {
        let snapshot = snapshot(
            &entries,
            &[ReferenceGrants {
                key,
                kind_mask: mask,
                expected: &[Some(pinned_id)],
            }],
            Vec::new(),
        )?;
        let evidence = snapshot.evidence(&entries)?;
        let outcome = ReferenceOutcome::resolved_with_evidence(
            from,
            &ReferenceRelation::new(RELATION, SOURCE),
            target.clone(),
            claim,
            &(&evidence, &KEYS),
        );
        match expected {
            Some(present_to) => assert_eq!(outcome?.edge().map(|edge| edge.to()), Some(present_to)),
            None => assert_eq!(outcome, Err(CodecError::Resolution)),
        }
    }
    let candidates = [to, another];
    let claim = ReferenceOutcome::ambiguous(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        target,
        &candidates,
        &KEYS,
    )?;
    let snapshot = snapshot(
        &entries,
        &[ReferenceGrants {
            key,
            kind_mask: 3,
            expected: &[Some(&id)],
        }],
        vec![claim],
    )?;
    let reloaded = snapshot.reload(&entries)?;
    let [outcome] = reloaded.entries() else {
        return Err(CodecError::Resolution.into());
    };
    let expected: Resolution<'_> = Resolution::Ambiguous(Box::new(candidates));
    assert_eq!(outcome.claimed_resolution(), &expected);
    assert_eq!(outcome.resolution(), ResolutionStatus::VerifiedAmbiguous);
    assert!(outcome.edge().is_none());
    Ok(())
}

#[test]
fn pinned_reload_requires_both_exact_ambiguity_and_unique_sibling() -> Result<(), TestError> {
    let fixture = Fixture::new()?;
    let observation = observe_in_kind(OTHER, "b", "match")?;
    let [a, b, c] = fixture.entries();
    let other = EndpointEvidence::new(&observation, &[]);
    let entries = [a, b, c, other];
    let (from, to) = (a.endpoint(), c.endpoint());
    let candidates = [b.endpoint(), other.endpoint()];
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedRootText,
        &[],
        "match",
        &[KIND, OTHER],
    )?;
    let b_id = ResourceId::parse(b.endpoint().id())?;
    let c_id = ResourceId::parse(to.id())?;
    let grants = [ReferenceGrants {
        key: ReferenceGrantKey::new(from, RELATION, SOURCE, &target)?,
        kind_mask: 3,
        expected: &[Some(&b_id), Some(&c_id)],
    }];
    let resolved = ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        target.clone(),
        to,
        &KEYS,
    )?;
    let ambiguous = ReferenceOutcome::ambiguous(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        target.clone(),
        &candidates,
        &KEYS,
    )?;
    let unresolved = ReferenceOutcome::unresolved(
        from,
        &ReferenceRelation::new(RELATION, SOURCE),
        target,
        &KEYS,
    )?;
    let complete = snapshot(&entries, &grants, vec![resolved.clone(), ambiguous.clone()])?;
    let assert_complete = || -> Result<(), TestError> {
        let reloaded = complete.reload(&entries)?;
        let [next_resolved, next_ambiguous] = reloaded.entries() else {
            return Err(CodecError::Resolution.into());
        };
        let Resolution::Ambiguous(found) = next_ambiguous.claimed_resolution() else {
            return Err(CodecError::Resolution.into());
        };
        assert_eq!(found.as_ref(), candidates.as_slice());
        assert_eq!(
            next_ambiguous.resolution(),
            ResolutionStatus::VerifiedAmbiguous
        );
        assert_eq!(
            next_resolved.resolution(),
            ResolutionStatus::VerifiedResolved
        );
        for key in KEYS {
            let mut edges = reloaded.edges_for_evidence(key);
            let edge = edges.next().ok_or(CodecError::Resolution)?;
            assert_eq!(
                (edge.from(), edge.to(), edge.evidence_keys()),
                (from, to, KEYS.as_slice()),
            );
            assert!(edges.next().is_none());
        }
        Ok(())
    };
    assert_complete()?;
    for claims in [vec![resolved, unresolved], vec![ambiguous]] {
        let incomplete = snapshot(&entries, &grants, claims)?;
        assert_eq!(incomplete.reload(&entries), Err(CodecError::Resolution));
    }
    assert_complete()
}

#[test]
fn ambiguity_paths_charge_both_kind_searches() -> Result<(), TestError> {
    let fixture = Fixture::new()?;
    let entries @ [a, b, c] = fixture.entries();
    let evidence = EndpointEvidenceSet {
        entries: &entries,
        authority: [[0; 32]; 2],
        native_authority: Some(census::complete(u32::try_from(entries.len())?, 1)),
        retired: CensusMembers::empty(),
        grants: None,
    };
    let target = target()?;
    let candidates = [b.endpoint(), c.endpoint()];
    let cost = entries.iter().try_fold(10_u64, |cost, entry| {
        let bytes = u64::try_from(entry.observation.record().as_bytes().len())
            .map_err(|_| CodecError::Bound)?;
        cost.checked_add(bytes).ok_or(CodecError::Bound)
    })?;
    let short = cost.checked_sub(1).ok_or(CodecError::Bound)?;
    for (allowance, succeeds) in [(short, false), (cost, true)] {
        let mut legacy_budget = ScanBudget(allowance);
        let legacy = verify_ambiguous(
            a.endpoint(),
            &target,
            (RELATION, SOURCE),
            &candidates,
            &evidence,
            &mut legacy_budget,
        );
        let mut granted_budget = ScanBudget(allowance);
        let granted = candidate_bits(
            &target,
            &candidates,
            &evidence,
            1,
            None,
            &mut granted_budget,
        );
        if succeeds {
            let proof = legacy?.ok_or(CodecError::Resolution)?;
            assert!(proof.endpoint.is_none());
            assert_eq!(proof.scan_bytes, cost);
            assert_eq!(granted?, 0b11);
            assert_eq!(
                (legacy_budget.remaining(), granted_budget.remaining()),
                (0, 0),
            );
        } else {
            assert!(matches!(legacy, Err(CodecError::Bound)));
            assert_eq!(granted, Err(CodecError::Bound));
        }
    }
    Ok(())
}

#[test]
fn granted_scan_precharges_each_admitted_kind_even_if_no_rows_match() -> Result<(), TestError> {
    let fixture = Fixture::new()?;
    let entries = fixture.entries();
    let evidence = EndpointEvidenceSet {
        entries: &entries,
        authority: [[0; 32]; 2],
        native_authority: Some(census::complete(u32::try_from(entries.len())?, 1)),
        retired: CensusMembers::empty(),
        grants: None,
    };
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedRootText,
        &[],
        "match",
        &[KIND, OTHER],
    )?;
    for (mask, cost, short) in [(1, 7, 6), (3, 14, 13)] {
        let mut budget = ScanBudget(short);
        assert!(matches!(
            granted_scan(&target, &evidence, mask, Some("missing"), &mut budget),
            Err(CodecError::Bound),
        ));
        assert_eq!(budget.remaining(), short);

        let mut next_budget = ScanBudget(cost);
        assert!(matches!(
            granted_scan(&target, &evidence, mask, Some("missing"), &mut next_budget),
            Ok(CensusScan::Zero),
        ));
        assert_eq!(next_budget.remaining(), 0);
    }
    Ok(())
}

#[test]
fn complete_verification_charges_each_pinned_cohort_at_exact_boundary() -> Result<(), TestError> {
    let fixture = Fixture::new()?;
    let entries = fixture.entries();
    let [a, b, _] = entries;
    let target = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedRootText,
        &[],
        "match",
        &[KIND, OTHER],
    )?;
    let d_id = ResourceId::parse("d")?;
    let e_id = ResourceId::parse("e")?;
    let d_expected = [Some(&d_id)];
    let e_expected = [Some(&e_id)];
    let mut grants = [
        (
            ReferenceGrantKey::new(a.endpoint(), RELATION, SOURCE, &target)?,
            d_expected.as_slice(),
        ),
        (
            ReferenceGrantKey::new(b.endpoint(), RELATION, SOURCE, &target)?,
            e_expected.as_slice(),
        ),
    ];
    grants.sort_unstable_by_key(|(key, _)| *key);
    let inner_grants = grants.map(|(key, expected)| ReferenceGrants {
        key,
        kind_mask: 0b11,
        expected,
    });
    let claims = vec![
        ReferenceOutcome::unresolved(
            a.endpoint(),
            &ReferenceRelation::new(RELATION, SOURCE),
            target.clone(),
            &KEYS,
        )?,
        ReferenceOutcome::unresolved(
            b.endpoint(),
            &ReferenceRelation::new(RELATION, SOURCE),
            target,
            &KEYS,
        )?,
    ];
    let pinned = snapshot(&entries, &inner_grants, claims)?;
    let evidence = pinned.evidence(&entries)?;
    let section = pinned.reload(&entries)?;
    let grant_index = evidence.grants.as_ref().ok_or(CodecError::Resolution)?;

    for (allowance, expected_remaining) in [(27, Some(13)), (28, None)] {
        let mut budget = ScanBudget(allowance);
        let verified = grant_index.verify_complete(section.entries(), &evidence, &mut budget, true);
        match expected_remaining {
            Some(remaining) => {
                assert_eq!(verified, Err(CodecError::Bound));
                assert_eq!(budget.remaining(), remaining);
            }
            None => {
                verified?;
                assert_eq!(budget.remaining(), 0);
            }
        }
    }
    Ok(())
}
