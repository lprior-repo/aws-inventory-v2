use crate::support::{
    ABSENT_KIND, ACCOUNT, KIND, OTHER_KIND, REGION, encode_with_provenance, endpoint, reference,
    resolved_outcome,
};
use inventory_assessment::snapshot::s05::{
    CodecError, Endpoint, MAX_CANDIDATES, MAX_EVIDENCE_KEYS, MAX_PATH_FIELDS, MAX_SECTION_ENTRIES,
    Reference, ReferenceOutcome, ReferenceSection, Resolution,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::EdgeSource;

#[test]
fn two_sources_for_one_edge_stay_traceable_through_codec() -> Result<(), Box<dyn std::error::Error>>
{
    let outcome = resolved_outcome()?;
    assert!(outcome.evidence_traceable());
    assert_eq!(outcome.evidence_keys(), &["evidence-a", "evidence-b"]);
    assert_eq!(outcome.provenance(), EdgeSource::ReviewedRule);
    assert_eq!(outcome.relation(), "attached-to");
    assert_eq!(outcome.from().id(), "i-source");

    let edge = outcome.edge().ok_or("resolved outcome lacks an edge")?;
    assert_eq!(edge.from().resource_key()?, outcome.from().resource_key()?);
    assert_eq!(edge.to().id(), "i-target");
    assert_eq!(edge.evidence_keys(), &["evidence-a", "evidence-b"]);
    assert_eq!(edge.provenance(), EdgeSource::ReviewedRule);

    let bytes = outcome.encode_to_vec()?;
    let decoded = ReferenceOutcome::decode(&bytes)?;
    assert_eq!(decoded, outcome);
    assert_eq!(decoded.evidence_keys(), &["evidence-a", "evidence-b"]);
    assert_eq!(decoded.target().path(), &[101]);
    assert_eq!(decoded.target().mode(), RelationTargetMode::SelectedFields);
    assert_eq!(decoded.target().candidate_kinds(), &[KIND, OTHER_KIND]);
    assert_eq!(decoded.target().value(), "i-field-value");
    assert!(decoded.evidence_traceable());

    let mut buffer = Vec::new();
    let mut encoder = minicbor::Encoder::new(&mut buffer);
    outcome.encode(&mut encoder)?;
    assert_eq!(buffer, bytes);
    Ok(())
}

#[test]
fn section_preserves_resolved_ambiguous_and_unresolved_outcomes()
-> Result<(), Box<dyn std::error::Error>> {
    let resolved = resolved_outcome()?;
    let target = reference()?;
    let ambiguous = ReferenceOutcome::ambiguous(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::Model,
        target.clone(),
        &[endpoint("i-a")?, endpoint("i-b")?],
        &["evidence-a"],
    )?;
    assert!(!ambiguous.evidence_traceable());
    assert!(ambiguous.edge().is_none());
    let Resolution::Ambiguous(candidates) = ambiguous.resolution() else {
        return Err("ambiguous outcome lost its candidates".into());
    };
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates.first().map(|item| item.id()), Some("i-a"));
    assert_eq!(candidates.get(1).map(|item| item.id()), Some("i-b"));

    let unresolved = ReferenceOutcome::unresolved(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::InferredExact,
        reference()?,
        &["evidence-a"],
    )?;
    assert!(unresolved.edge().is_none());
    assert_eq!(unresolved.provenance(), EdgeSource::InferredExact);

    let section = ReferenceSection::new(vec![
        resolved.clone(),
        ambiguous.clone(),
        unresolved.clone(),
    ])?;
    let bytes = section.encode_to_vec()?;
    let decoded = ReferenceSection::decode(&bytes)?;
    assert_eq!(decoded, section);
    assert_eq!(decoded.entries().len(), 3);
    assert_eq!(decoded.entries().first(), Some(&resolved));
    assert_eq!(decoded.entries().get(1), Some(&ambiguous));
    assert_eq!(decoded.entries().get(2), Some(&unresolved));

    let empty = ReferenceSection::new(Vec::new())?;
    let empty_bytes = empty.encode_to_vec()?;
    assert_eq!(ReferenceSection::decode(&empty_bytes)?, empty);
    Ok(())
}

#[test]
fn broken_endpoint_cannot_resolve_and_previous_success_is_not_reused()
-> Result<(), Box<dyn std::error::Error>> {
    let valid = resolved_outcome()?;
    let valid_bytes = valid.encode_to_vec()?;
    assert_eq!(ReferenceOutcome::decode(&valid_bytes)?, valid);

    let wrong_account = Endpoint::new("210987654321", REGION, KIND, "i-target")?;
    assert_eq!(
        ReferenceOutcome::resolved(
            endpoint("i-source")?,
            "attached-to",
            EdgeSource::Model,
            reference()?,
            wrong_account,
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );

    let wrong_region = Endpoint::new(ACCOUNT, "eu-west-1", KIND, "i-target")?;
    assert_eq!(
        ReferenceOutcome::resolved(
            endpoint("i-source")?,
            "attached-to",
            EdgeSource::Model,
            reference()?,
            wrong_region,
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );

    let wrong_kind = Endpoint::new(ACCOUNT, REGION, ABSENT_KIND, "i-target")?;
    assert_eq!(
        ReferenceOutcome::resolved(
            endpoint("i-source")?,
            "attached-to",
            EdgeSource::Model,
            reference()?,
            wrong_kind,
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );

    assert_eq!(
        Endpoint::new(ACCOUNT, REGION, KIND, "i-broken\0"),
        Err(CodecError::Endpoint)
    );
    assert_eq!(
        Endpoint::new("12345", REGION, KIND, "i-target"),
        Err(CodecError::Endpoint)
    );
    assert_eq!(
        Endpoint::new(ACCOUNT, "", KIND, "i-target"),
        Err(CodecError::Endpoint)
    );
    assert_eq!(
        Endpoint::new(ACCOUNT, REGION, "", "i-target"),
        Err(CodecError::Endpoint)
    );
    assert_eq!(
        Endpoint::new(ACCOUNT, REGION, KIND, ""),
        Err(CodecError::Endpoint)
    );

    let after = ReferenceOutcome::decode(&valid_bytes)?;
    assert_eq!(after, valid);
    assert!(after.edge().is_some());
    Ok(())
}

#[test]
fn canonical_targets_require_exact_endpoint_id() -> Result<(), Box<dyn std::error::Error>> {
    let canonical = Reference::new(
        ACCOUNT,
        REGION,
        KIND,
        RelationTargetMode::CanonicalId,
        &[],
        "i-canonical",
        &[KIND],
    )?;
    let matching = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::Model,
        canonical.clone(),
        endpoint("i-canonical")?,
        &["evidence-a"],
    )?;
    let matching_bytes = matching.encode_to_vec()?;
    let decoded = ReferenceOutcome::decode(&matching_bytes)?;
    assert_eq!(decoded, matching);

    assert_eq!(
        ReferenceOutcome::resolved(
            endpoint("i-source")?,
            "attached-to",
            EdgeSource::Model,
            canonical.clone(),
            endpoint("i-other")?,
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );
    assert_eq!(
        ReferenceOutcome::ambiguous(
            endpoint("i-source")?,
            "attached-to",
            EdgeSource::Model,
            canonical,
            &[endpoint("i-canonical")?, endpoint("i-other")?],
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );

    assert_eq!(
        Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::CanonicalId,
            &[1],
            "i-canonical",
            &[KIND],
        ),
        Err(CodecError::Target)
    );
    Ok(())
}

#[test]
fn ambiguous_target_remains_unresolved_without_edge() -> Result<(), Box<dyn std::error::Error>> {
    let outcome = ReferenceOutcome::ambiguous(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::Model,
        reference()?,
        &[endpoint("i-a")?, endpoint("i-b")?],
        &["evidence-a", "evidence-b"],
    )?;
    assert!(outcome.edge().is_none());
    let outcome_bytes = outcome.encode_to_vec()?;
    assert_eq!(ReferenceOutcome::decode(&outcome_bytes)?, outcome);

    assert_eq!(
        ReferenceOutcome::ambiguous(
            endpoint("i-source")?,
            "attached-to",
            EdgeSource::Model,
            reference()?,
            &[endpoint("i-b")?, endpoint("i-a")?],
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );
    assert_eq!(
        ReferenceOutcome::ambiguous(
            endpoint("i-source")?,
            "attached-to",
            EdgeSource::Model,
            reference()?,
            &[endpoint("i-a")?, endpoint("i-a")?],
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );
    assert_eq!(
        ReferenceOutcome::ambiguous(
            endpoint("i-source")?,
            "attached-to",
            EdgeSource::Model,
            reference()?,
            &[endpoint("i-a")?],
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );
    assert_eq!(
        ReferenceOutcome::ambiguous(
            endpoint("i-source")?,
            "attached-to",
            EdgeSource::Model,
            reference()?,
            &[],
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );
    Ok(())
}

#[test]
fn evidence_keys_are_bounded_sorted_unique_printable_ascii()
-> Result<(), Box<dyn std::error::Error>> {
    let one = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::Model,
        reference()?,
        endpoint("i-target")?,
        &["evidence-a"],
    )?;
    assert!(!one.evidence_traceable());

    for keys in [
        Vec::new(),
        vec!["b", "a"],
        vec!["a", "a"],
        vec![""],
        vec!["bad key"],
        vec!["bad\nkey"],
        vec!["bad\u{7f}key"],
    ] {
        assert_eq!(
            ReferenceOutcome::resolved(
                endpoint("i-source")?,
                "attached-to",
                EdgeSource::Model,
                reference()?,
                endpoint("i-target")?,
                &keys,
            ),
            Err(CodecError::Evidence)
        );
    }
    let too_long = "a".repeat(129);
    assert_eq!(
        ReferenceOutcome::resolved(
            endpoint("i-source")?,
            "attached-to",
            EdgeSource::Model,
            reference()?,
            endpoint("i-target")?,
            &[too_long.as_str()],
        ),
        Err(CodecError::Evidence)
    );
    let max_key = "a".repeat(128);
    let max_outcome = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::Model,
        reference()?,
        endpoint("i-target")?,
        &[max_key.as_str()],
    )?;
    let max_outcome_bytes = max_outcome.encode_to_vec()?;
    assert_eq!(ReferenceOutcome::decode(&max_outcome_bytes)?, max_outcome);

    let generated: Vec<String> = (0..MAX_EVIDENCE_KEYS)
        .map(|index| format!("evidence-{index:02}"))
        .collect();
    let keys: Vec<&str> = generated.iter().map(String::as_str).collect();
    let max_evidence = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::Model,
        reference()?,
        endpoint("i-target")?,
        &keys,
    )?;
    assert!(max_evidence.evidence_traceable());
    let max_evidence_bytes = max_evidence.encode_to_vec()?;
    assert_eq!(ReferenceOutcome::decode(&max_evidence_bytes)?, max_evidence);

    let mut overflow = generated;
    overflow.push("evidence-64".to_owned());
    let overflow_keys: Vec<&str> = overflow.iter().map(String::as_str).collect();
    assert_eq!(
        ReferenceOutcome::resolved(
            endpoint("i-source")?,
            "attached-to",
            EdgeSource::Model,
            reference()?,
            endpoint("i-target")?,
            &overflow_keys,
        ),
        Err(CodecError::Evidence)
    );
    Ok(())
}

#[test]
fn target_paths_and_candidate_kinds_enforce_bounds() -> Result<(), Box<dyn std::error::Error>> {
    let one = Reference::new(
        ACCOUNT,
        REGION,
        KIND,
        RelationTargetMode::SelectedFields,
        &[1],
        "i-field-value",
        &[KIND],
    )?;
    assert_eq!(one.path(), &[1]);
    let eight = [1_u32, 2, 3, 4, 5, 6, 7, 8];
    let max_path = Reference::new(
        ACCOUNT,
        REGION,
        KIND,
        RelationTargetMode::SelectedFields,
        &eight,
        "i-field-value",
        &[KIND],
    )?;
    assert_eq!(max_path.path().len(), MAX_PATH_FIELDS);

    assert_eq!(
        Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::SelectedFields,
            &[],
            "i-field-value",
            &[KIND],
        ),
        Err(CodecError::Target)
    );
    let nine = [1_u32, 2, 3, 4, 5, 6, 7, 8, 9];
    assert_eq!(
        Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::SelectedFields,
            &nine,
            "i-field-value",
            &[KIND],
        ),
        Err(CodecError::Target)
    );
    assert_eq!(
        Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::SelectedFields,
            &[0],
            "i-field-value",
            &[KIND],
        ),
        Err(CodecError::Target)
    );
    assert_eq!(
        Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::SelectedRootText,
            &[1],
            "i-field-value",
            &[KIND],
        ),
        Err(CodecError::Target)
    );

    assert_eq!(
        Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::CanonicalId,
            &[],
            "i-field-value",
            &[],
        ),
        Err(CodecError::Target)
    );
    assert_eq!(
        Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::CanonicalId,
            &[],
            "i-field-value",
            &[OTHER_KIND],
        ),
        Err(CodecError::Target)
    );
    assert_eq!(
        Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::CanonicalId,
            &[],
            "i-field-value",
            &[OTHER_KIND, KIND],
        ),
        Err(CodecError::Target)
    );
    assert_eq!(
        Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::CanonicalId,
            &[],
            "i-field-value",
            &[KIND, KIND],
        ),
        Err(CodecError::Target)
    );

    let kinds: Vec<String> = (0..MAX_CANDIDATES.saturating_sub(1))
        .map(|index| format!("AWS::Test::Kind{index:02}"))
        .collect();
    let mut sorted: Vec<&str> = kinds.iter().map(String::as_str).collect();
    sorted.push(KIND);
    sorted.sort_unstable();
    let max_kinds = Reference::new(
        ACCOUNT,
        REGION,
        KIND,
        RelationTargetMode::CanonicalId,
        &[],
        "i-field-value",
        &sorted,
    )?;
    assert_eq!(max_kinds.candidate_kinds().len(), MAX_CANDIDATES);

    let mut overflow_kinds = sorted;
    overflow_kinds.push("AWS::Test::Kind64");
    overflow_kinds.sort_unstable();
    assert_eq!(
        Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::CanonicalId,
            &[],
            "i-field-value",
            &overflow_kinds,
        ),
        Err(CodecError::Target)
    );
    Ok(())
}

#[test]
fn ambiguous_candidate_bound_and_section_bound_hold() -> Result<(), Box<dyn std::error::Error>> {
    let generated_ids: Vec<String> = (0..MAX_CANDIDATES)
        .map(|index| format!("i-candidate-{index:02}"))
        .collect();
    let endpoints: Vec<Endpoint<'_>> = generated_ids
        .iter()
        .map(|id| endpoint(id.as_str()))
        .collect::<Result<_, _>>()?;
    let max_ambiguous = ReferenceOutcome::ambiguous(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::Model,
        reference()?,
        &endpoints,
        &["evidence-a"],
    )?;
    let max_ambiguous_bytes = max_ambiguous.encode_to_vec()?;
    let decoded = ReferenceOutcome::decode(&max_ambiguous_bytes)?;
    assert_eq!(decoded, max_ambiguous);
    let Resolution::Ambiguous(candidates) = decoded.resolution() else {
        return Err("ambiguous candidates lost after decode".into());
    };
    assert_eq!(candidates.len(), MAX_CANDIDATES);

    let mut overflow_ids = generated_ids;
    overflow_ids.push(format!("i-candidate-{MAX_CANDIDATES:02}"));
    let overflow: Vec<Endpoint<'_>> = overflow_ids
        .iter()
        .map(|id| endpoint(id.as_str()))
        .collect::<Result<_, _>>()?;
    assert_eq!(
        ReferenceOutcome::ambiguous(
            endpoint("i-source")?,
            "attached-to",
            EdgeSource::Model,
            reference()?,
            &overflow,
            &["evidence-a"],
        ),
        Err(CodecError::Resolution)
    );

    let entry = resolved_outcome()?;
    let entries = vec![entry; MAX_SECTION_ENTRIES];
    let section = ReferenceSection::new(entries.clone())?;
    let section_bytes = section.encode_to_vec()?;
    let decoded_section = ReferenceSection::decode(&section_bytes)?;
    assert_eq!(decoded_section.entries().len(), MAX_SECTION_ENTRIES);

    let mut overflow_entries = entries;
    overflow_entries.push(resolved_outcome()?);
    assert_eq!(
        ReferenceSection::new(overflow_entries),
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

    let mut wrong_status = bytes.clone();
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
