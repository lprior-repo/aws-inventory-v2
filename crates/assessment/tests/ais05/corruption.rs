use crate::support::{
    ACCOUNT, KIND, REGION, endpoint, occurrences, outcome_layout, reference, replace_at,
    replace_occurrence, resolved_outcome, swap_occurrences,
};
use inventory_assessment::snapshot::s05::{
    CodecError, Reference, ReferenceOutcome, ReferenceSection,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::EdgeSource;

#[test]
fn corrupt_endpoint_decoding_rejects_after_valid_success() -> Result<(), Box<dyn std::error::Error>>
{
    let valid = resolved_outcome()?;
    let bytes = valid.encode_to_vec()?;
    let layout = outcome_layout(&bytes)?;
    assert_eq!(ReferenceOutcome::decode(&bytes)?, valid);

    let broken_from = replace_occurrence(&bytes, b"i-source", b"i-\0ource", 0)?;
    assert_eq!(
        ReferenceOutcome::decode(&broken_from),
        Err(CodecError::Endpoint)
    );
    assert_eq!(ReferenceOutcome::decode(&bytes)?, valid);

    let broken_id = replace_occurrence(&bytes, b"i-target", b"i-\0get!!", 0)?;
    assert_eq!(
        ReferenceOutcome::decode(&broken_id),
        Err(CodecError::Resolution)
    );
    assert_eq!(ReferenceOutcome::decode(&bytes)?, valid);

    let canonical_target = Reference::new(
        ACCOUNT,
        REGION,
        KIND,
        RelationTargetMode::CanonicalId,
        &[],
        "i-target",
        &[KIND],
    )?;
    let canonical = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        canonical_target,
        endpoint("i-target")?,
        &["evidence-a", "evidence-b"],
    )?;
    let canonical_bytes = canonical.encode_to_vec()?;
    assert_eq!(ReferenceOutcome::decode(&canonical_bytes)?, canonical);
    let mismatched_canonical = replace_occurrence(&canonical_bytes, b"i-target", b"i-other!", 1)?;
    assert_eq!(
        ReferenceOutcome::decode(&mismatched_canonical),
        Err(CodecError::Resolution)
    );
    assert_eq!(ReferenceOutcome::decode(&canonical_bytes)?, canonical);

    let other_account = b"210987654321";
    let wrong_account = replace_occurrence(&bytes, ACCOUNT.as_bytes(), other_account, 2)?;
    assert_eq!(
        ReferenceOutcome::decode(&wrong_account),
        Err(CodecError::Resolution)
    );
    assert_eq!(ReferenceOutcome::decode(&bytes)?, valid);

    let wrong_region = replace_occurrence(&bytes, REGION.as_bytes(), b"eu-west-1", 2)?;
    assert_eq!(
        ReferenceOutcome::decode(&wrong_region),
        Err(CodecError::Resolution)
    );
    assert_eq!(ReferenceOutcome::decode(&bytes)?, valid);

    let wrong_kind = replace_occurrence(&bytes, KIND.as_bytes(), b"AWS::EC9::Instance", 3)?;
    assert_eq!(
        ReferenceOutcome::decode(&wrong_kind),
        Err(CodecError::Resolution)
    );
    assert_eq!(ReferenceOutcome::decode(&bytes)?, valid);

    let resolution_header = layout
        .resolution
        .0
        .checked_add(1)
        .ok_or("resolution header overflow")?;
    let wrong_endpoint_array = replace_at(&bytes, resolution_header, &[0x83])?;
    assert_eq!(
        ReferenceOutcome::decode(&wrong_endpoint_array),
        Err(CodecError::Resolution)
    );
    assert_eq!(ReferenceOutcome::decode(&bytes)?, valid);

    let resolution_kind = layout
        .resolution
        .0
        .checked_add(2)
        .ok_or("resolution kind overflow")?;
    let wrong_endpoint_str = replace_at(&bytes, resolution_kind, &[0x0c])?;
    assert_eq!(
        ReferenceOutcome::decode(&wrong_endpoint_str),
        Err(CodecError::Resolution)
    );
    let after = ReferenceOutcome::decode(&bytes)?;
    assert_eq!(after, valid);
    assert!(after.edge().is_some());
    Ok(())
}

#[test]
fn corrupt_ambiguous_candidates_and_evidence_fail_closed() -> Result<(), Box<dyn std::error::Error>>
{
    let ambiguous = ReferenceOutcome::ambiguous(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::Model,
        reference()?,
        &[endpoint("i-a")?, endpoint("i-b")?],
        &["evidence-a", "evidence-b"],
    )?;
    let ambiguous_bytes = ambiguous.encode_to_vec()?;
    let ambiguous_layout = outcome_layout(&ambiguous_bytes)?;
    assert_eq!(ReferenceOutcome::decode(&ambiguous_bytes)?, ambiguous);
    let span_bytes = ambiguous_bytes
        .get(ambiguous_layout.resolution.0..ambiguous_layout.resolution.1)
        .ok_or("resolution span missing")?;
    let left_at = ambiguous_layout
        .resolution
        .0
        .checked_add(
            *occurrences(span_bytes, b"i-a")
                .first()
                .ok_or("candidate a missing")?,
        )
        .ok_or("candidate a offset overflow")?;
    let right_at = ambiguous_layout
        .resolution
        .0
        .checked_add(
            *occurrences(span_bytes, b"i-b")
                .first()
                .ok_or("candidate b missing")?,
        )
        .ok_or("candidate b offset overflow")?;
    let swapped_left = replace_at(&ambiguous_bytes, left_at, b"i-b")?;
    let swapped = replace_at(&swapped_left, right_at, b"i-a")?;
    assert_eq!(
        ReferenceOutcome::decode(&swapped),
        Err(CodecError::Resolution)
    );
    assert_eq!(ReferenceOutcome::decode(&ambiguous_bytes)?, ambiguous);

    let broken_candidate = replace_occurrence(&ambiguous_bytes, b"i-a", b"a\0b", 0)?;
    assert_eq!(
        ReferenceOutcome::decode(&broken_candidate),
        Err(CodecError::Resolution)
    );
    let wrong_candidate_kind =
        replace_occurrence(&ambiguous_bytes, KIND.as_bytes(), b"AWS::EC9::Instance", 4)?;
    assert_eq!(
        ReferenceOutcome::decode(&wrong_candidate_kind),
        Err(CodecError::Resolution)
    );
    assert_eq!(ReferenceOutcome::decode(&ambiguous_bytes)?, ambiguous);

    let resolved = resolved_outcome()?;
    let bytes = resolved.encode_to_vec()?;
    let layout = outcome_layout(&bytes)?;
    assert_eq!(ReferenceOutcome::decode(&bytes)?, resolved);
    let swapped_evidence = swap_occurrences(&bytes, b"evidence-a", b"evidence-b")?;
    assert_eq!(
        ReferenceOutcome::decode(&swapped_evidence),
        Err(CodecError::Evidence)
    );
    assert_eq!(ReferenceOutcome::decode(&bytes)?, resolved);
    let invalid_key = replace_occurrence(&bytes, b"evidence-a", b"evidence \0", 0)?;
    assert_eq!(
        ReferenceOutcome::decode(&invalid_key),
        Err(CodecError::Evidence)
    );
    assert_eq!(ReferenceOutcome::decode(&bytes)?, resolved);

    let zero_count = replace_at(&bytes, layout.evidence.0, &[0x80])?;
    assert_eq!(
        ReferenceOutcome::decode(&zero_count),
        Err(CodecError::Evidence)
    );
    let one_count = replace_at(&bytes, layout.evidence.0, &[0x81])?;
    assert_eq!(
        ReferenceOutcome::decode(&one_count),
        Err(CodecError::Trailing)
    );
    let three_count = replace_at(&bytes, layout.evidence.0, &[0x83])?;
    assert_eq!(
        ReferenceOutcome::decode(&three_count),
        Err(CodecError::Malformed)
    );

    let mut overflow_count = bytes
        .get(..layout.evidence.0)
        .ok_or("evidence header missing")?
        .to_vec();
    overflow_count.extend_from_slice(&[0x98, 0x41]);
    let evidence_body = layout
        .evidence
        .0
        .checked_add(1)
        .ok_or("evidence header overflow")?;
    overflow_count.extend_from_slice(bytes.get(evidence_body..).ok_or("evidence body missing")?);
    assert_eq!(
        ReferenceOutcome::decode(&overflow_count),
        Err(CodecError::Evidence)
    );
    assert_eq!(ReferenceOutcome::decode(&bytes)?, resolved);
    Ok(())
}

#[test]
fn corrupt_unresolved_and_section_entries_fail_after_success()
-> Result<(), Box<dyn std::error::Error>> {
    let unresolved = ReferenceOutcome::unresolved(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::InferredExact,
        reference()?,
        &["evidence-a"],
    )?;
    let bytes = unresolved.encode_to_vec()?;
    let layout = outcome_layout(&bytes)?;
    assert_eq!(ReferenceOutcome::decode(&bytes)?, unresolved);
    let resolution_len = layout
        .resolution
        .1
        .checked_sub(layout.resolution.0)
        .ok_or("resolution span underflow")?;
    assert_eq!(resolution_len, 1);
    let one_candidate = replace_at(&bytes, layout.resolution.0, &[0x81])?;
    assert_eq!(
        ReferenceOutcome::decode(&one_candidate),
        Err(CodecError::Resolution)
    );
    let two_candidates = replace_at(&bytes, layout.resolution.0, &[0x82])?;
    assert_eq!(
        ReferenceOutcome::decode(&two_candidates),
        Err(CodecError::Resolution)
    );
    let malformed_status = replace_at(&bytes, layout.status, &[0xff])?;
    assert_eq!(
        ReferenceOutcome::decode(&malformed_status),
        Err(CodecError::Malformed)
    );
    let invalid_status = replace_at(&bytes, layout.status, &[4])?;
    assert_eq!(
        ReferenceOutcome::decode(&invalid_status),
        Err(CodecError::Resolution)
    );
    assert_eq!(ReferenceOutcome::decode(&bytes)?, unresolved);

    let resolved = resolved_outcome()?;
    let section = ReferenceSection::new(vec![resolved.clone(), resolved.clone()])?;
    let section_bytes = section.encode_to_vec()?;
    assert_eq!(ReferenceSection::decode(&section_bytes)?, section);

    let broken_first = replace_occurrence(&section_bytes, b"i-target", b"i-\0ther!", 0)?;
    assert_eq!(
        ReferenceSection::decode(&broken_first),
        Err(CodecError::Resolution)
    );
    assert_eq!(ReferenceSection::decode(&section_bytes)?, section);
    let broken_second = replace_occurrence(&section_bytes, b"i-target", b"i-\0get!!", 1)?;
    assert_eq!(
        ReferenceSection::decode(&broken_second),
        Err(CodecError::Resolution)
    );
    assert_eq!(ReferenceSection::decode(&section_bytes)?, section);

    let wrong_declared = replace_at(&section_bytes, 2, &[3])?;
    assert_eq!(
        ReferenceSection::decode(&wrong_declared),
        Err(CodecError::Malformed)
    );
    assert_eq!(ReferenceSection::decode(&section_bytes)?, section);
    Ok(())
}
