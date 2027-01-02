use crate::support::{
    SnapshotPins, committed, committed_snapshot, endpoint, endpoint_evidence, observation,
    reference, wildcard_grant, write_directory_header,
};
use inventory_assessment::snapshot::s01::{SectionDirectory, SectionKind};
use inventory_assessment::snapshot::s05::{
    CodecError, EndpointEvidence, ReferenceOutcome, ReferenceRelation, ReferenceSection,
};
use inventory_core::inventory::EdgeSource;
use sha2::{Digest, Sha256};

fn nonminimal_header_version(
    directory: &SectionDirectory,
    file: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let header = directory.encode()?;
    if header.get(..2) != Some(&[0x84, 0x01][..]) {
        return Err("unexpected directory header".into());
    }
    let shifted_end = header.len().checked_add(1).ok_or(CodecError::Bound)?;
    let mut output = file.to_vec();
    output
        .get_mut(3..shifted_end)
        .ok_or(CodecError::Bound)?
        .copy_from_slice(header.get(2..).ok_or(CodecError::Bound)?);
    output
        .get_mut(1..3)
        .ok_or(CodecError::Bound)?
        .copy_from_slice(&[0x18, 0x01]);
    Ok(output)
}

fn detached_directory(
    directory: &SectionDirectory,
    file_length: usize,
) -> Result<SectionDirectory, Box<dyn std::error::Error>> {
    Ok(SectionDirectory::build(
        0,
        directory.frames().to_vec(),
        u64::try_from(file_length)?,
    )?)
}

fn with_trailing_records_byte(
    directory: &SectionDirectory,
    file: &[u8],
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn std::error::Error>> {
    let records = directory.verify(SectionKind::Records, file)?;
    directory.verify(SectionKind::Edges, file)?;
    directory.verify(SectionKind::Authority, file)?;
    let records_start = usize::try_from(records.frame.offset)?;
    let records_end = records_start
        .checked_add(records.bytes.len())
        .ok_or(CodecError::Bound)?;
    let extended_records_end = records_end.checked_add(1).ok_or(CodecError::Bound)?;
    let output_length = file.len().checked_add(1).ok_or(CodecError::Bound)?;
    let mut output = Vec::with_capacity(output_length);
    output.extend_from_slice(file.get(..records_end).ok_or(CodecError::Bound)?);
    output.push(0);
    output.extend_from_slice(file.get(records_end..).ok_or(CodecError::Bound)?);

    let mut frames = directory.frames().to_vec();
    let records_frame = frames
        .iter_mut()
        .find(|frame| frame.kind == SectionKind::Records)
        .ok_or("Records frame missing")?;
    records_frame.length = records_frame
        .length
        .checked_add(1)
        .ok_or(CodecError::Bound)?;
    records_frame.digest = Sha256::digest(
        output
            .get(records_start..extended_records_end)
            .ok_or(CodecError::Bound)?,
    )
    .into();
    let insertion_offset = u64::try_from(records_end)?;
    for frame in &mut frames {
        if frame.kind != SectionKind::Records && frame.offset >= insertion_offset {
            frame.offset = frame.offset.checked_add(1).ok_or(CodecError::Bound)?;
        }
    }

    let extended_directory = SectionDirectory::build(
        directory.required_bitmap(),
        frames,
        u64::try_from(output.len())?,
    )?;
    write_directory_header(&extended_directory, &mut output)?;
    Ok((extended_directory, output))
}

fn assert_traceable_edges(
    section: &ReferenceSection<'_>,
) -> Result<(), Box<dyn std::error::Error>> {
    for evidence in ["evidence-a", "evidence-b"] {
        let mut edges = section.edges_for_evidence(evidence);
        let edge = edges.next().ok_or("verified edge missing")?;
        assert_eq!(edge.from().id(), "i-source");
        assert_eq!(edge.to().id(), "i-target");
        assert_eq!(edge.relation(), "attached-to");
        assert_eq!(edge.provenance(), EdgeSource::ReviewedRule);
        assert_eq!(edge.evidence_keys(), &["evidence-a", "evidence-b"]);
        assert!(edges.next().is_none());
    }
    Ok(())
}

#[test]
fn reload_accepts_nonminimal_padded_header_and_rejects_detached_directory()
-> Result<(), Box<dyn std::error::Error>> {
    let source = observation("i-source", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let [source_entry, target_entry] =
        [&source, &target].map(|observation| endpoint_evidence(observation, &[]));
    let entries: [EndpointEvidence<'_>; 2] = [source_entry, target_entry];
    let from = endpoint("i-source")?;
    let resolved_target = reference()?;
    let grants = [wildcard_grant(
        from,
        "attached-to",
        EdgeSource::ReviewedRule,
        &resolved_target,
    )?];
    let records = committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let outcome = ReferenceOutcome::resolved_with_evidence(
        from,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        resolved_target,
        endpoint("i-target")?,
        &(&evidence, &["evidence-a", "evidence-b"]),
    )?;
    let edge_bytes = ReferenceSection::new(vec![outcome])?.encode_to_vec()?;
    let (directory, canonical_file) = committed_snapshot(&entries, &grants, 1, &edge_bytes)?;
    let pins = SnapshotPins::new(&directory)?;
    let records_before = directory.verify(SectionKind::Records, &canonical_file)?;
    let edges_before = directory.verify(SectionKind::Edges, &canonical_file)?;
    let authority_before = directory.verify(SectionKind::Authority, &canonical_file)?;
    assert_eq!(records_before.frame.offset, 256);
    assert!(edges_before.frame.offset > records_before.frame.offset);
    assert!(u64::try_from(canonical_file.len())? > edges_before.frame.offset);

    let padded_file = nonminimal_header_version(&directory, &canonical_file)?;
    assert_eq!(padded_file.get(1..3), Some(&[0x18, 0x01][..]));
    assert_eq!(padded_file.len(), canonical_file.len());
    let records_after = directory.verify(SectionKind::Records, &padded_file)?;
    let edges_after = directory.verify(SectionKind::Edges, &padded_file)?;
    assert_eq!(records_after.frame, records_before.frame);
    assert_eq!(records_after.bytes, records_before.bytes);
    assert_eq!(edges_after.frame, edges_before.frame);
    assert_eq!(edges_after.bytes, edges_before.bytes);

    let reloaded = pins.reload(&directory, &padded_file, &entries)?;
    assert_traceable_edges(&reloaded)?;

    let canonical_reloaded = pins.reload(&directory, &canonical_file, &entries)?;
    assert_traceable_edges(&canonical_reloaded)?;

    let (trailing_records_directory, trailing_records_file) =
        with_trailing_records_byte(&directory, &canonical_file)?;
    let trailing_records =
        trailing_records_directory.verify(SectionKind::Records, &trailing_records_file)?;
    let trailing_edges =
        trailing_records_directory.verify(SectionKind::Edges, &trailing_records_file)?;
    let trailing_authority =
        trailing_records_directory.verify(SectionKind::Authority, &trailing_records_file)?;
    let trailing_records_header = trailing_records_directory.encode()?;
    assert_eq!(
        trailing_records_file.get(..trailing_records_header.len()),
        Some(trailing_records_header.as_slice())
    );
    assert_eq!(
        SectionDirectory::decode(
            &trailing_records_header,
            u64::try_from(trailing_records_file.len())?,
        )?,
        trailing_records_directory
    );
    assert_eq!(trailing_records.frame.count, records_before.frame.count);
    assert_eq!(trailing_records.frame.count, 2);
    assert_eq!(
        trailing_records.frame.length,
        records_before.frame.length + 1
    );
    assert_ne!(trailing_records.frame.digest, records_before.frame.digest);
    assert_eq!(
        trailing_records.frame.digest,
        <[u8; 32]>::from(Sha256::digest(trailing_records.bytes))
    );
    assert_eq!(
        trailing_records.bytes.get(..records_before.bytes.len()),
        Some(records_before.bytes)
    );
    assert_eq!(
        trailing_records.bytes.get(records_before.bytes.len()..),
        Some(&[0][..])
    );
    assert_eq!(trailing_edges.frame.count, edges_before.frame.count);
    assert_eq!(trailing_edges.frame.offset, edges_before.frame.offset + 1);
    assert_eq!(trailing_edges.bytes, edges_before.bytes);
    let mut shifted_authority_frame = authority_before.frame;
    shifted_authority_frame.offset = shifted_authority_frame
        .offset
        .checked_add(1)
        .ok_or(CodecError::Bound)?;
    assert_eq!(trailing_authority.frame, shifted_authority_frame);
    assert_eq!(trailing_authority.bytes, authority_before.bytes);
    let trailing_records_digest: [u8; 32] = Sha256::digest(trailing_records.bytes).into();
    assert_eq!(trailing_records.frame.digest, trailing_records_digest);
    assert_eq!(
        SnapshotPins::new(&trailing_records_directory)?.reload(
            &trailing_records_directory,
            &trailing_records_file,
            &entries,
        ),
        Err(CodecError::Resolution)
    );
    let recovered = pins.reload(&directory, &canonical_file, &entries)?;
    assert_traceable_edges(&recovered)?;

    let mut wrong_count_frames = directory.frames().to_vec();
    let edges_frame = wrong_count_frames
        .iter_mut()
        .find(|frame| frame.kind == SectionKind::Edges)
        .ok_or("Edges frame missing")?;
    assert_eq!(edges_frame.count, 1);
    edges_frame.count = 0;
    let wrong_count_directory = SectionDirectory::build(
        directory.required_bitmap(),
        wrong_count_frames,
        u64::try_from(canonical_file.len())?,
    )?;
    let wrong_count_header = wrong_count_directory.encode()?;
    assert_eq!(wrong_count_header.len(), directory.encode()?.len());
    let mut wrong_count_file = canonical_file.clone();
    wrong_count_file
        .get_mut(..wrong_count_header.len())
        .ok_or(CodecError::Bound)?
        .copy_from_slice(&wrong_count_header);

    let wrong_records = wrong_count_directory.verify(SectionKind::Records, &wrong_count_file)?;
    let wrong_edges = wrong_count_directory.verify(SectionKind::Edges, &wrong_count_file)?;
    assert_eq!(wrong_records.bytes, records_before.bytes);
    assert_eq!(wrong_edges.bytes, edges_before.bytes);
    assert_eq!(wrong_edges.frame.count, 0);
    assert_eq!(
        ReferenceSection::decode(wrong_edges.bytes)?.entries().len(),
        1
    );
    assert_eq!(
        pins.reload(&wrong_count_directory, &wrong_count_file, &entries),
        Err(CodecError::Resolution)
    );
    let resolved_recovered = pins.reload(&directory, &canonical_file, &entries)?;
    assert_traceable_edges(&resolved_recovered)?;

    let detached = detached_directory(&directory, padded_file.len())?;
    assert_eq!(
        pins.reload(&detached, &padded_file, &entries),
        Err(CodecError::Resolution)
    );
    let reloaded_pins = pins.reload(&directory, &padded_file, &entries)?;
    assert_traceable_edges(&reloaded_pins)?;
    Ok(())
}
