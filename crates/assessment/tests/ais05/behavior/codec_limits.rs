use crate::support::{
    ACCOUNT, KIND, OTHER_KIND, REGION, committed, encode_with_provenance, endpoint,
    endpoint_evidence, observation, reference, resolved_outcome, resolved_outcome_for,
};
use inventory_assessment::snapshot::s01::{MAX_FILE_BYTES, MAX_SECTION_BYTES};
use inventory_assessment::snapshot::s05::{
    CodecError, Endpoint, MAX_CANDIDATES, MAX_EVIDENCE_KEYS, MAX_PATH_FIELDS, MAX_SECTION_ENTRIES,
    Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope, ReferenceSection, Resolution,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation};
use inventory_core::record::{
    Exclusions, FieldId, KeyRef, MAX_RECORD_BYTES, RecordBuilder, ValueRef,
};

fn outcome_for_keys<'a>(keys: &[&'a str]) -> Result<ReferenceOutcome<'a>, CodecError> {
    ReferenceOutcome::resolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        reference()?,
        endpoint("i-target")?,
        keys,
    )
}

#[test]
fn evidence_keys_are_bounded_sorted_unique_printable_ascii()
-> Result<(), Box<dyn std::error::Error>> {
    assert!(!outcome_for_keys(&["evidence-a"])?.evidence_traceable());

    let one_key = resolved_outcome_for(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::Model,
        reference()?,
        endpoint("i-target")?,
        &["evidence-a"],
    )?;
    let one_key_section = ReferenceSection::new(vec![one_key])?;
    let one_key_outcome = one_key_section
        .entries()
        .first()
        .ok_or("verified one-key outcome is absent")?;
    assert!(one_key_outcome.edge().is_some());
    assert_eq!(one_key_outcome.evidence_keys(), &["evidence-a"]);
    assert!(!one_key_outcome.evidence_traceable());
    assert_eq!(one_key_section.edges_for_evidence("evidence-a").count(), 1);
    assert!(
        one_key_section
            .edges_for_evidence("evidence-b")
            .next()
            .is_none()
    );

    let invalid_keys: [&[&str]; 7] = [
        &[],
        &["b", "a"],
        &["a", "a"],
        &[""],
        &["bad key"],
        &["bad\nkey"],
        &["bad\u{7f}key"],
    ];
    for keys in invalid_keys {
        assert_eq!(outcome_for_keys(keys), Err(CodecError::Evidence));
    }
    let too_long = "a".repeat(129);
    assert_eq!(
        outcome_for_keys(&[too_long.as_str()]),
        Err(CodecError::Evidence)
    );
    let max_key = "a".repeat(128);
    let max_outcome = outcome_for_keys(&[max_key.as_str()])?;
    let max_outcome_bytes = max_outcome.encode_to_vec()?;
    assert_eq!(ReferenceOutcome::decode(&max_outcome_bytes)?, max_outcome);

    let generated: Vec<String> = (0..=MAX_EVIDENCE_KEYS)
        .map(|index| format!("evidence-{index:02}"))
        .collect();
    let keys: Vec<&str> = generated.iter().map(String::as_str).collect();
    let max_keys = keys.get(..MAX_EVIDENCE_KEYS).ok_or(CodecError::Bound)?;
    let max_evidence = outcome_for_keys(max_keys)?;
    let verified = resolved_outcome_for(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::Model,
        reference()?,
        endpoint("i-target")?,
        max_keys,
    )?;
    assert!(verified.evidence_traceable());
    assert_eq!(verified.evidence_keys(), max_keys);
    let max_evidence_bytes = max_evidence.encode_to_vec()?;
    assert_eq!(ReferenceOutcome::decode(&max_evidence_bytes)?, max_evidence);
    assert_eq!(outcome_for_keys(&keys), Err(CodecError::Evidence));
    Ok(())
}

#[test]
fn target_paths_and_candidate_kinds_enforce_bounds() -> Result<(), Box<dyn std::error::Error>> {
    let field_target = |mode, path: &[u32]| {
        Reference::new(
            &ReferenceScope::new(ACCOUNT, REGION, KIND),
            mode,
            path,
            "i-field-value",
            &[KIND],
        )
    };
    let one = field_target(RelationTargetMode::SelectedFields, &[1])?;
    assert_eq!(one.path(), &[1]);
    let eight = [1_u32, 2, 3, 4, 5, 6, 7, 8];
    let max_path = field_target(RelationTargetMode::SelectedFields, &eight)?;
    assert_eq!(max_path.path().len(), MAX_PATH_FIELDS);

    let invalid_paths: [&[u32]; 3] = [&[], &[1, 2, 3, 4, 5, 6, 7, 8, 9], &[0]];
    for path in invalid_paths {
        assert_eq!(
            field_target(RelationTargetMode::SelectedFields, path),
            Err(CodecError::Target)
        );
    }
    assert_eq!(
        field_target(RelationTargetMode::SelectedRootText, &[1]),
        Err(CodecError::Target)
    );

    let canonical_kind_count = |kinds: &[&str]| {
        Reference::new(
            &ReferenceScope::new(ACCOUNT, REGION, KIND),
            RelationTargetMode::CanonicalId,
            &[],
            "i-field-value",
            kinds,
        )
        .map(|target| target.candidate_kinds().len())
    };
    let invalid_kinds: [&[&str]; 4] = [&[], &[OTHER_KIND], &[OTHER_KIND, KIND], &[KIND, KIND]];
    for kinds in invalid_kinds {
        assert_eq!(canonical_kind_count(kinds), Err(CodecError::Target));
    }
    let kinds: Vec<String> = (0..MAX_CANDIDATES.saturating_sub(1))
        .map(|index| format!("AWS::Test::Kind{index:02}"))
        .collect();
    let mut sorted: Vec<&str> = kinds.iter().map(String::as_str).collect();
    sorted.push(KIND);
    sorted.sort_unstable();
    assert_eq!(canonical_kind_count(&sorted)?, MAX_CANDIDATES);

    let mut overflow_kinds = sorted;
    overflow_kinds.push("AWS::Test::Kind64");
    overflow_kinds.sort_unstable();
    assert_eq!(
        canonical_kind_count(&overflow_kinds),
        Err(CodecError::Target)
    );
    Ok(())
}

fn outcome_for_candidates<'a>(
    candidates: &[Endpoint<'a>],
) -> Result<ReferenceOutcome<'a>, CodecError> {
    ReferenceOutcome::ambiguous(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        reference()?,
        candidates,
        &["evidence-a"],
    )
}

fn large_target_observation() -> Result<Observation, Box<dyn std::error::Error>> {
    let padding = "x".repeat(9 * 1024 * 1024);
    let mut builder = RecordBuilder::new(MAX_RECORD_BYTES, 8, 10)?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(101)?)),
        ValueRef::Text("i-field-value"),
    )?;
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(102)?)),
        ValueRef::Text(&padding),
    )?;
    builder.end()?;
    Ok(Observation::new(
        endpoint("i-target")?.resource_key()?,
        builder.finish()?,
        &Exclusions::none(),
        None,
    )?)
}

fn assert_verified_edges(section: &ReferenceSection<'_>) {
    for key in ["evidence-a", "evidence-b"] {
        let mut count = 0;
        for edge in section.edges_for_evidence(key) {
            assert_eq!(edge.from().id(), "i-source");
            assert_eq!(edge.to().id(), "i-target");
            assert_eq!(edge.relation(), "attached-to");
            assert_eq!(edge.provenance(), EdgeSource::Model);
            assert_eq!(edge.evidence_keys(), &["evidence-a", "evidence-b"]);
            count += 1;
        }
        assert_eq!(count, 28);
    }
}

#[test]
fn verified_section_roundtrip_obeys_aggregate_scan_budget() -> Result<(), Box<dyn std::error::Error>>
{
    let mut observations = vec![observation("i-source", "source-value")?];
    observations.push(large_target_observation()?);
    observations.sort_unstable_by(|left, right| left.key().cmp(right.key()));
    let scan_cost = observations
        .iter()
        .try_fold(0_u64, |total, observation| {
            u64::try_from(observation.record().as_bytes().len())
                .ok()
                .and_then(|bytes| total.checked_add(bytes))
        })
        .ok_or(CodecError::Bound)?;
    assert!(scan_cost.checked_mul(28).ok_or(CodecError::Bound)? <= MAX_FILE_BYTES);
    assert!(scan_cost.checked_mul(29).ok_or(CodecError::Bound)? > MAX_FILE_BYTES);

    let entries = observations
        .iter()
        .map(|observation| endpoint_evidence(observation, &[]))
        .collect::<Vec<_>>();
    let from = endpoint("i-source")?;
    let selector = reference()?;
    let grant = crate::support::wildcard_grant(from, "attached-to", EdgeSource::Model, &selector)?;
    let records = committed(&entries, &[grant])?;
    let evidence = records.evidence(&entries)?;
    let target = endpoint("i-target")?;
    let outcome = ReferenceOutcome::resolved_with_evidence(
        from,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        selector,
        target,
        &(&evidence, &["evidence-a", "evidence-b"]),
    )?;
    let section = ReferenceSection::new(vec![outcome.clone(); 28])?;
    let bytes = section.encode_to_vec()?;
    let decoded = ReferenceSection::decode_with_evidence(&bytes, &evidence)?;
    assert_eq!(decoded, section);
    assert_verified_edges(&decoded);
    assert_eq!(
        ReferenceSection::new(vec![outcome; 29]),
        Err(CodecError::Bound)
    );
    Ok(())
}

#[test]
fn ambiguous_candidate_bound_and_section_bound_hold() -> Result<(), Box<dyn std::error::Error>> {
    let ids: Vec<String> = (0..=MAX_CANDIDATES)
        .map(|index| format!("i-candidate-{index:02}"))
        .collect();
    let endpoints: Vec<Endpoint<'_>> = ids
        .iter()
        .map(|id| endpoint(id))
        .collect::<Result<_, _>>()?;
    let max_candidates = endpoints.get(..MAX_CANDIDATES).ok_or(CodecError::Bound)?;
    let max_ambiguous = outcome_for_candidates(max_candidates)?;
    let max_ambiguous_bytes = max_ambiguous.encode_to_vec()?;
    let decoded = ReferenceOutcome::decode(&max_ambiguous_bytes)?;
    assert_eq!(decoded, max_ambiguous);
    assert!(decoded.edge().is_none());
    let Resolution::Ambiguous(candidates) = decoded.claimed_resolution() else {
        return Err("ambiguous candidates lost after decode".into());
    };
    assert_eq!(candidates.len(), MAX_CANDIDATES);
    assert_eq!(
        outcome_for_candidates(&endpoints),
        Err(CodecError::Resolution)
    );

    let section = ReferenceSection::new(vec![resolved_outcome()?; MAX_SECTION_ENTRIES])?;
    let section_bytes = section.encode_to_vec()?;
    let decoded_section = ReferenceSection::decode(&section_bytes)?;
    assert_eq!(decoded_section.entries().len(), MAX_SECTION_ENTRIES);
    assert!(
        decoded_section
            .entries()
            .iter()
            .all(|entry| entry.edge().is_none())
    );
    assert_eq!(
        ReferenceSection::new(vec![
            resolved_outcome()?;
            MAX_SECTION_ENTRIES.saturating_add(1)
        ]),
        Err(CodecError::Bound)
    );
    Ok(())
}

#[test]
fn directory_byte_budget_includes_all_cbor_headers() -> Result<(), Box<dyn std::error::Error>> {
    let limit = usize::try_from(MAX_SECTION_BYTES)?;
    let ids: Vec<_> = (0..MAX_CANDIDATES)
        .map(|index| format!("{index:02}{}", "x".repeat(4094)))
        .collect();
    let entry =
        |length: usize, extra: usize| -> Result<ReferenceOutcome<'_>, Box<dyn std::error::Error>> {
            let candidates = ids
                .iter()
                .enumerate()
                .map(|(i, id)| {
                    let inner_length = length
                        .checked_add(usize::from(i < extra))
                        .ok_or(CodecError::Bound)?;
                    endpoint(id.get(..inner_length).ok_or(CodecError::Endpoint)?)
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(ReferenceOutcome::ambiguous(
                endpoint("i-source")?,
                &ReferenceRelation::new("uses", EdgeSource::Model),
                reference()?,
                &candidates,
                &["one"],
            )?)
        };
    let base = entry(3800, 0)?.encode_to_vec()?.len();
    let base_section_size = MAX_SECTION_ENTRIES
        .checked_mul(base)
        .and_then(|size| size.checked_add(8))
        .ok_or(CodecError::Bound)?;
    let remaining = limit
        .checked_sub(base_section_size)
        .ok_or(CodecError::Bound)?;
    let slots = MAX_SECTION_ENTRIES
        .checked_mul(MAX_CANDIDATES)
        .ok_or(CodecError::Bound)?;
    let length = 3800_usize
        .checked_add(remaining.checked_div(slots).ok_or(CodecError::Bound)?)
        .ok_or(CodecError::Bound)?;
    let extra_bytes = remaining.checked_rem(slots).ok_or(CodecError::Bound)?;
    let build = |delta: usize| -> Result<_, Box<dyn std::error::Error>> {
        let mut extra = extra_bytes.checked_add(delta).ok_or(CodecError::Bound)?;
        let entries = (0..MAX_SECTION_ENTRIES)
            .map(|_| {
                let extend = extra.min(MAX_CANDIDATES);
                extra = extra.saturating_sub(extend);
                entry(length, extend)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ReferenceSection::new(entries))
    };
    let section = build(0)??;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(limit.checked_add(1).ok_or(CodecError::Bound)?)?;
    section.encode(&mut minicbor::Encoder::new(&mut bytes))?;
    assert_eq!(bytes.len(), limit);
    assert_eq!(ReferenceSection::decode(&bytes)?, section);
    assert_eq!(build(1)?, Err(CodecError::Bound));
    bytes.push(0);
    assert_eq!(ReferenceSection::decode(&bytes), Err(CodecError::Bound));
    assert_eq!(ReferenceOutcome::decode(&bytes), Err(CodecError::Bound));
    assert_eq!(
        ReferenceSection::decode(&[0x83, 1, 0x19, 1, 1, 0x99, 1, 1]),
        Err(CodecError::Bound)
    );
    Ok(())
}

#[test]
fn malformed_trailing_and_versioned_inputs_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    let outcome = resolved_outcome()?;
    let bytes = outcome.encode_to_vec()?;
    assert_eq!(ReferenceOutcome::decode(&[]), Err(CodecError::Malformed));
    assert_eq!(
        ReferenceOutcome::decode(&[0xff]),
        Err(CodecError::Malformed)
    );
    assert_eq!(
        ReferenceOutcome::decode(&[0x80]),
        Err(CodecError::Malformed)
    );
    assert_eq!(
        ReferenceOutcome::decode(&[0x88, 0x01, 0x01]),
        Err(CodecError::Malformed)
    );
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert_eq!(
        ReferenceOutcome::decode(&trailing),
        Err(CodecError::Trailing)
    );
    let truncated = bytes.get(1..).ok_or("encoded outcome lacks header")?;
    assert_eq!(
        ReferenceOutcome::decode(truncated),
        Err(CodecError::Malformed)
    );

    let mut wrong_version = bytes.clone();
    *wrong_version
        .get_mut(1)
        .ok_or("encoded outcome lacks version")? = 2;
    assert_eq!(
        ReferenceOutcome::decode(&wrong_version),
        Err(CodecError::Version)
    );

    let mut wrong_status = bytes;
    *wrong_status
        .get_mut(2)
        .ok_or("encoded outcome lacks status")? = 0;
    assert_eq!(
        ReferenceOutcome::decode(&wrong_status),
        Err(CodecError::Resolution)
    );

    let wrong_provenance = encode_with_provenance(9)?;
    assert_eq!(
        ReferenceOutcome::decode(&wrong_provenance),
        Err(CodecError::Provenance)
    );

    let section = ReferenceSection::new(vec![outcome])?;
    let section_bytes = section.encode_to_vec()?;
    assert_eq!(ReferenceSection::decode(&[]), Err(CodecError::Malformed));
    let mut section_trailing = section_bytes.clone();
    section_trailing.push(1);
    assert_eq!(
        ReferenceSection::decode(&section_trailing),
        Err(CodecError::Trailing)
    );
    let mut section_version = section_bytes;
    *section_version
        .get_mut(1)
        .ok_or("encoded section lacks version")? = 2;
    assert_eq!(
        ReferenceSection::decode(&section_version),
        Err(CodecError::Version)
    );
    Ok(())
}
