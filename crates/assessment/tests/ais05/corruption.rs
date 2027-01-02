use crate::support::{
    ACCOUNT, KIND, REGION, SnapshotPins, committed, committed_snapshot_with_coverage, endpoint,
    observation, outcome_layout, reference, replace_at, replace_occurrence, resolved_outcome,
    swap_occurrences, wildcard_grant, write_directory_header,
};
use inventory_assessment::snapshot::s01::{DirectoryError, SectionDirectory, SectionKind};
use inventory_assessment::snapshot::s05::{
    CodecError, EndpointEvidence, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
    ReferenceSection, Resolution, ResolutionStatus,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::EdgeSource;
use sha2::{Digest, Sha256};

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
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::CanonicalId,
        &[],
        "i-target",
        &[KIND],
    )?;
    let source_record = observation("i-source", "source")?;
    let target_record = observation("i-target", "i-field-value")?;
    let entries = [
        EndpointEvidence::new(&source_record, &[]),
        EndpointEvidence::new(&target_record, &[]),
    ];
    let from = endpoint("i-source")?;
    let grants = [wildcard_grant(
        from,
        "attached-to",
        EdgeSource::ReviewedRule,
        &canonical_target,
    )?];
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let canonical = ReferenceOutcome::resolved_with_evidence(
        from,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        canonical_target,
        endpoint("i-target")?,
        &(&evidence, &["evidence-a", "evidence-b"]),
    )?;
    let canonical_bytes = canonical.encode_to_vec()?;
    let canonical_unverified = ReferenceOutcome::decode(&canonical_bytes)?;
    assert_eq!(canonical_unverified, canonical);
    assert!(canonical_unverified.edge().is_none());
    let verified = ReferenceOutcome::decode_with_evidence(&canonical_bytes, &evidence)?;
    let edge = verified.edge().ok_or("canonical edge was not verified")?;
    assert_eq!(edge.to(), endpoint("i-target")?);
    assert_eq!(edge.evidence_keys(), &["evidence-a", "evidence-b"]);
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
    assert!(after.edge().is_none());
    Ok(())
}

#[test]
fn corrupt_ambiguous_candidates_and_evidence_fail_closed() -> Result<(), Box<dyn std::error::Error>>
{
    let a = observation("i-a", "i-field-value")?;
    let b = observation("i-b", "i-field-value")?;
    let source = observation("i-source", "source")?;
    let entries = [
        EndpointEvidence::new(&a, &[]),
        EndpointEvidence::new(&b, &[]),
        EndpointEvidence::new(&source, &[]),
    ];
    let from = endpoint("i-source")?;
    let selector = reference()?;
    let grants = [wildcard_grant(
        from,
        "attached-to",
        EdgeSource::Model,
        &selector,
    )?];
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let ambiguous = ReferenceOutcome::ambiguous_with_evidence(
        from,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        selector,
        &[endpoint("i-a")?, endpoint("i-b")?],
        &(&evidence, &["evidence-a", "evidence-b"]),
    )?;
    let ambiguous_bytes = ambiguous.encode_to_vec()?;
    let decoded_ambiguous = ReferenceOutcome::decode(&ambiguous_bytes)?;
    assert_eq!(decoded_ambiguous, ambiguous);
    assert!(decoded_ambiguous.edge().is_none());
    let consume = |input: &[u8]| -> Result<(), CodecError> {
        let verified = ReferenceOutcome::decode_with_evidence(input, &evidence)?;
        assert_eq!(verified, ambiguous);
        assert_eq!(verified.resolution(), ResolutionStatus::VerifiedAmbiguous);
        assert!(verified.edge().is_none());
        Ok(())
    };
    consume(&ambiguous_bytes)?;
    let swapped = swap_occurrences(&ambiguous_bytes, b"i-a", b"i-b")?;
    assert_eq!(
        ReferenceOutcome::decode(&swapped),
        Err(CodecError::Resolution)
    );
    assert_eq!(consume(&swapped), Err(CodecError::Resolution));
    consume(&ambiguous_bytes)?;

    let broken_candidate = replace_occurrence(&ambiguous_bytes, b"i-a", b"a\0b", 0)?;
    assert_eq!(
        ReferenceOutcome::decode(&broken_candidate),
        Err(CodecError::Resolution)
    );
    assert_eq!(consume(&broken_candidate), Err(CodecError::Resolution));
    let unobserved_candidate = replace_occurrence(&ambiguous_bytes, b"i-b", b"i-c", 0)?;
    assert!(
        ReferenceOutcome::decode(&unobserved_candidate)?
            .edge()
            .is_none()
    );
    assert_eq!(consume(&unobserved_candidate), Err(CodecError::Resolution));
    let false_unique = ReferenceOutcome::resolved(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        reference()?,
        endpoint("i-a")?,
        &["evidence-a", "evidence-b"],
    )?
    .encode_to_vec()?;
    assert_eq!(consume(&false_unique), Err(CodecError::Resolution));
    consume(&ambiguous_bytes)?;
    let wrong_candidate_kind =
        replace_occurrence(&ambiguous_bytes, KIND.as_bytes(), b"AWS::EC9::Instance", 4)?;
    assert_eq!(
        ReferenceOutcome::decode(&wrong_candidate_kind),
        Err(CodecError::Resolution)
    );
    assert_eq!(consume(&wrong_candidate_kind), Err(CodecError::Resolution));
    consume(&ambiguous_bytes)?;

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
        &ReferenceRelation::new("attached-to", EdgeSource::InferredExact),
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

    let source = observation("i-source", "source")?;
    let target = observation("i-target", "i-field-value")?;
    let entries = [
        EndpointEvidence::new(&source, &[]),
        EndpointEvidence::new(&target, &[]),
    ];
    let grants = [wildcard_grant(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        &reference()?,
    )?];
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let resolved = ReferenceOutcome::resolved_with_evidence(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference()?,
        endpoint("i-target")?,
        &(&evidence, &["evidence-a", "evidence-b"]),
    )?;
    let section = ReferenceSection::new(vec![resolved.clone(), resolved])?;
    let section_bytes = section.encode_to_vec()?;
    assert_eq!(ReferenceSection::decode(&section_bytes)?, section);
    let consume = |input: &[u8]| -> Result<(), CodecError> {
        let decoded = ReferenceSection::decode_with_evidence(input, &evidence)?;
        assert_eq!(decoded, section);
        assert_resolved_section_edges(&decoded);
        Ok(())
    };
    consume(&section_bytes)?;

    for (slot, replacement) in [b"i-\0ther!", b"i-\0get!!"].into_iter().enumerate() {
        let broken = replace_occurrence(&section_bytes, b"i-target", replacement, slot)?;
        assert_eq!(
            ReferenceSection::decode(&broken),
            Err(CodecError::Resolution)
        );
        assert_eq!(consume(&broken), Err(CodecError::Resolution));
        consume(&section_bytes)?;
    }

    let unobserved_second = replace_occurrence(&section_bytes, b"i-target", b"i-ghost!", 1)?;
    let unverified = ReferenceSection::decode(&unobserved_second)?;
    let ghost = unverified
        .entries()
        .get(1)
        .ok_or("second outcome missing")?;
    assert_eq!(ghost.resolution(), ResolutionStatus::UnverifiedClaim);
    assert!(ghost.edge().is_none());
    assert!(!ghost.evidence_traceable());
    assert!(matches!(
        ghost.claimed_resolution(),
        Resolution::Resolved(endpoint) if endpoint.id() == "i-ghost!"
    ));
    for key in ["evidence-a", "evidence-b"] {
        assert!(unverified.edges_for_evidence(key).next().is_none());
    }
    assert_eq!(
        unverified.clone().revalidate(&evidence),
        Err(CodecError::Resolution)
    );
    assert_eq!(ghost.resolution(), ResolutionStatus::UnverifiedClaim);
    assert!(!ghost.evidence_traceable());
    assert_eq!(consume(&unobserved_second), Err(CodecError::Resolution));
    let recovered = ReferenceSection::decode(&section_bytes)?.revalidate(&evidence)?;
    assert_eq!(recovered, section);
    assert_resolved_section_edges(&recovered);
    consume(&section_bytes)?;

    let wrong_declared = replace_at(&section_bytes, 2, &[3])?;
    assert_eq!(
        ReferenceSection::decode(&wrong_declared),
        Err(CodecError::Malformed)
    );
    assert_eq!(ReferenceSection::decode(&section_bytes)?, section);
    Ok(())
}

#[test]
fn stale_records_with_rebuilt_directory_fail_closed_then_reload_current_records()
-> Result<(), Box<dyn std::error::Error>> {
    let source = observation("i-source", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let entries = [
        EndpointEvidence::new(&source, &[]),
        EndpointEvidence::new(&target, &[]),
    ];
    let grants = [wildcard_grant(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        &reference()?,
    )?];
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let outcome = ReferenceOutcome::resolved_with_evidence(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference()?,
        endpoint("i-target")?,
        &(&evidence, &["evidence-a", "evidence-b"]),
    )?;
    let section = ReferenceSection::new(vec![outcome.clone(), outcome])?;
    let edge_bytes = section.encode_to_vec()?;
    let (directory, mut file) = committed_snapshot_with_coverage(
        &entries,
        &grants,
        2,
        &edge_bytes,
        inventory_assessment::snapshot::s06::RecordOutcome::Complete,
    )?;

    let pins = SnapshotPins::new(&directory)?;
    let current = pins.reload(&directory, &file, &entries)?;
    assert_eq!(current, section);
    assert_resolved_section_edges(&current);
    directory.verify(SectionKind::Authority, &file)?;
    let records_frame = directory
        .frames()
        .iter()
        .find(|frame| frame.kind == SectionKind::Records)
        .copied()
        .ok_or("Records frame missing")?;
    let records_start = usize::try_from(records_frame.offset)?;
    let records_end = records_start
        .checked_add(usize::try_from(records_frame.length)?)
        .ok_or(CodecError::Bound)?;
    let marker = b"source-value";
    let marker_offset = file
        .get(records_start..records_end)
        .and_then(|item_records| {
            item_records
                .windows(marker.len())
                .position(|window| window == marker)
        })
        .and_then(|offset| records_start.checked_add(offset))
        .ok_or("source record marker missing")?;
    let marker_end = marker_offset
        .checked_add(marker.len())
        .ok_or(CodecError::Bound)?;
    file.get_mut(marker_offset..marker_end)
        .ok_or(CodecError::Bound)?
        .copy_from_slice(b"stale--value");

    let mut stale_frames = directory.frames().to_vec();
    let stale_records = stale_frames
        .iter_mut()
        .find(|frame| frame.kind == SectionKind::Records)
        .ok_or("Records frame missing")?;
    stale_records.digest = Sha256::digest(
        file.get(records_start..records_end)
            .ok_or(CodecError::Bound)?,
    )
    .into();
    let stale_directory = SectionDirectory::build(
        directory.required_bitmap(),
        stale_frames,
        u64::try_from(file.len())?,
    )?;
    write_directory_header(&stale_directory, &mut file)?;
    assert_eq!(
        directory.verify(SectionKind::Records, &file),
        Err(DirectoryError::DigestMismatch)
    );
    let resolved_stale_records = stale_directory.verify(SectionKind::Records, &file)?;
    assert!(
        resolved_stale_records
            .bytes
            .windows(marker.len())
            .any(|window| { window == b"stale--value" })
    );
    assert_eq!(
        pins.reload(&stale_directory, &file, &entries),
        Err(CodecError::Resolution)
    );
    assert_eq!(
        SnapshotPins::new(&stale_directory)?.reload(&stale_directory, &file, &entries),
        Err(CodecError::Resolution)
    );

    file.get_mut(marker_offset..marker_end)
        .ok_or(CodecError::Bound)?
        .copy_from_slice(marker);
    write_directory_header(&directory, &mut file)?;
    let recovered = pins.reload(&directory, &file, &entries)?;
    assert_eq!(recovered, section);
    assert_resolved_section_edges(&recovered);
    Ok(())
}

#[test]
fn incomplete_snapshot_coverage_is_denied_before_valid_reload()
-> Result<(), Box<dyn std::error::Error>> {
    let source = observation("i-source", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let entries = [
        EndpointEvidence::new(&source, &[]),
        EndpointEvidence::new(&target, &[]),
    ];
    let grants = [wildcard_grant(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        &reference()?,
    )?];
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let outcome = ReferenceOutcome::resolved_with_evidence(
        endpoint("i-source")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference()?,
        endpoint("i-target")?,
        &(&evidence, &["evidence-a", "evidence-b"]),
    )?;
    let section = ReferenceSection::new(vec![outcome.clone(), outcome])?;
    let edge_bytes = section.encode_to_vec()?;

    let (incomplete_directory, incomplete_file) = committed_snapshot_with_coverage(
        &entries,
        &grants,
        2,
        &edge_bytes,
        inventory_assessment::snapshot::s06::RecordOutcome::Partial,
    )?;
    assert_eq!(
        SnapshotPins::new(&incomplete_directory)?.reload(
            &incomplete_directory,
            &incomplete_file,
            &entries
        ),
        Err(CodecError::Resolution)
    );

    let (directory, file) = committed_snapshot_with_coverage(
        &entries,
        &grants,
        2,
        &edge_bytes,
        inventory_assessment::snapshot::s06::RecordOutcome::Complete,
    )?;
    let reloaded = SnapshotPins::new(&directory)?.reload(&directory, &file, &entries)?;
    assert_eq!(reloaded, section);
    assert_resolved_section_edges(&reloaded);
    Ok(())
}

fn assert_resolved_section_edges(section: &ReferenceSection<'_>) {
    let keys = ["evidence-a", "evidence-b"];
    let expected = (
        "i-source",
        "i-target",
        "attached-to",
        EdgeSource::ReviewedRule,
        keys.as_slice(),
    );
    for key in keys {
        let observed = section.edges_for_evidence(key).map(|edge| {
            (
                edge.from().id(),
                edge.to().id(),
                edge.relation(),
                edge.provenance(),
                edge.evidence_keys(),
            )
        });
        assert!(
            observed.eq([expected, expected]),
            "unexpected directed edges for {key}"
        );
    }
    assert!(section.edges_for_evidence("absent-key").next().is_none());
}
