use inventory_assessment::snapshot::{
    s01::{SectionCodec, SectionDirectory, SectionFrame, SectionKind},
    s05::{
        CodecError, Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
        ReferenceSection,
    },
    s06::{AuthorityScope, AuthoritySnapshot, RecordOutcome},
};
use inventory_core::{
    catalog::runtime::RelationTargetMode,
    inventory::{EdgeSource, Observation},
    record::{Exclusions, ValueRef, scalar_record},
};
use sha2::{Digest, Sha256};

pub(super) fn references(data: &[u8]) {
    if let Ok(outcome) = ReferenceOutcome::decode(data) {
        let encoded = outcome.encode_to_vec();
        assert_eq!(
            encoded
                .as_deref()
                .ok()
                .and_then(|wire| ReferenceOutcome::decode(wire).ok())
                .as_ref(),
            Some(&outcome)
        );
        assert!(outcome.edge().is_none());
    }
    if let Ok(section) = ReferenceSection::decode(data) {
        for query in section
            .entries()
            .iter()
            .flat_map(|entry| entry.evidence_keys())
            .take(16)
        {
            assert!(section.edges_for_evidence(query).next().is_none());
        }
        if let Some((_, truncated)) = data.split_last() {
            assert!(ReferenceSection::decode(truncated).is_err());
        }
        let encoded = section.encode_to_vec();
        assert_eq!(
            encoded
                .as_deref()
                .ok()
                .and_then(|wire| ReferenceSection::decode(wire).ok())
                .as_ref(),
            Some(&section)
        );
    }
}

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "Fixture::Example::Record";
const EVIDENCE_KEYS: [&str; 2] = ["evidence-a", "evidence-b"];

pub(super) fn reference_replay(data: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let expected = if data.get(1).is_some_and(|byte| byte & 1 == 1) {
        "matched"
    } else {
        "match"
    };
    let changed = if expected == "match" {
        "not-match"
    } else {
        "not-matched"
    };
    let from = Endpoint::new(ACCOUNT, REGION, KIND, "a")?;
    let to = Endpoint::new(ACCOUNT, REGION, KIND, "b")?;
    let source_observation = observed(from, "source")?;
    let target_observation = observed(to, expected)?;
    let changed_observation = observed(to, changed)?;
    let entries = [
        EndpointEvidence::new(&source_observation, &[]),
        EndpointEvidence::new(&target_observation, &[]),
    ];
    let changed_entries = [
        entries[0],
        EndpointEvidence::new(&changed_observation, &[]),
    ];
    let target = Reference::new(
        ACCOUNT,
        REGION,
        KIND,
        RelationTargetMode::SelectedRootText,
        &[],
        expected,
        &[KIND],
    )?;
    let outcome = ReferenceOutcome::resolved(
        from,
        "links",
        EdgeSource::Model,
        target,
        to,
        &EVIDENCE_KEYS,
    )?;
    let outcome_wire = outcome.encode_to_vec()?;
    let section = ReferenceSection::new(vec![outcome])?;
    let (directory, file) = reference_snapshot(&entries, &section)?;
    let evidence = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let (changed_directory, changed_file) = reference_snapshot(&changed_entries, &section)?;
    replay_reference_projection(
        &directory,
        &file,
        &entries,
        &changed_directory,
        &changed_file,
        &changed_entries,
        &outcome_wire,
        &evidence,
        from,
        to,
    )
}

fn replay_reference_projection(
    directory: &SectionDirectory,
    file: &[u8],
    entries: &[EndpointEvidence<'_>],
    changed_directory: &SectionDirectory,
    changed_file: &[u8],
    changed_entries: &[EndpointEvidence<'_>],
    outcome_wire: &[u8],
    evidence: &EndpointEvidenceSet<'_>,
    from: Endpoint<'_>,
    to: Endpoint<'_>,
) -> Result<(), Box<dyn std::error::Error>> {
    let first = ReferenceSection::decode_from_snapshot(directory, file, entries)?;
    assert_outcome_projection(outcome_wire, evidence, from, to)?;
    assert_section_projection(&first, from, to);

    reject_mutated_projection(
        changed_directory,
        changed_file,
        changed_entries,
        outcome_wire,
    )?;

    let replayed = ReferenceSection::decode_from_snapshot(directory, file, entries)?;
    assert_section_projection(&replayed, from, to);
    assert_outcome_projection(
        outcome_wire,
        &EndpointEvidenceSet::new(entries, directory, file)?,
        from,
        to,
    )?;
    Ok(())
}

fn assert_outcome_projection(
    wire: &[u8],
    evidence: &EndpointEvidenceSet<'_>,
    from: Endpoint<'_>,
    to: Endpoint<'_>,
) -> Result<(), CodecError> {
    let outcome = ReferenceOutcome::decode_with_evidence(wire, evidence)?;
    assert_projected_edge(outcome.edge(), from, to);
    Ok(())
}

fn reject_mutated_projection(
    directory: &SectionDirectory,
    file: &[u8],
    entries: &[EndpointEvidence<'_>],
    outcome_wire: &[u8],
) -> Result<(), CodecError> {
    let evidence = EndpointEvidenceSet::new(entries, directory, file)?;
    assert_eq!(
        ReferenceOutcome::decode_with_evidence(outcome_wire, &evidence),
        Err(CodecError::Resolution)
    );
    assert_eq!(
        ReferenceSection::decode_from_snapshot(directory, file, entries),
        Err(CodecError::Resolution)
    );
    Ok(())
}

fn observed(
    endpoint: Endpoint<'_>,
    text: &str,
) -> Result<Observation, Box<dyn std::error::Error>> {
    Ok(Observation::new(
        endpoint.resource_key()?,
        scalar_record(ValueRef::Text(text))?,
        &Exclusions::none(),
        None,
    )?)
}

fn reference_snapshot(
    entries: &[EndpointEvidence<'_>],
    section: &ReferenceSection<'_>,
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn std::error::Error>> {
    let mut file = vec![0; 256];
    EndpointEvidenceSet::encode_records(
        entries,
        RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut file),
    )?;
    let records = snapshot_frame(SectionKind::Records, entries.len(), 256, &file)?;
    let authority = AuthoritySnapshot {
        resource_count: u32::try_from(entries.len())?,
        scopes: vec![AuthorityScope {
            outcome: RecordOutcome::Complete,
            members: (0..u32::try_from(entries.len())?).collect(),
            selected_prefixes: Vec::new(),
            generation: 1,
            authority_generation: 1,
            observed_sweep_ids: vec![[1; 16]],
            completed_sweep_ids: vec![[1; 16]],
            missing_complete: 0,
        }],
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    };
    let offset = file.len();
    file.extend_from_slice(&authority.encode()?);
    let authority_frame = snapshot_frame(SectionKind::Authority, 1, offset, &file)?;
    let offset = file.len();
    section.encode(&mut minicbor::Encoder::new(&mut file))?;
    let edges = snapshot_frame(SectionKind::Edges, section.entries().len(), offset, &file)?;
    let directory = SectionDirectory::build(
        0,
        vec![records, authority_frame, edges],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or(CodecError::Bound)?
        .copy_from_slice(&header);
    Ok((
        SectionDirectory::decode(&header, u64::try_from(file.len())?)?,
        file,
    ))
}

fn snapshot_frame(
    kind: SectionKind,
    count: usize,
    offset: usize,
    file: &[u8],
) -> Result<SectionFrame, Box<dyn std::error::Error>> {
    let bytes = file.get(offset..).ok_or(CodecError::Bound)?;
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count: u32::try_from(count)?,
        offset: u64::try_from(offset)?,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

fn assert_section_projection(section: &ReferenceSection<'_>, from: Endpoint<'_>, to: Endpoint<'_>) {
    for key in EVIDENCE_KEYS {
        let mut edges = section.edges_for_evidence(key);
        assert_projected_edge(edges.next(), from, to);
        assert!(edges.next().is_none());
    }
    assert!(section.edges_for_evidence("unrelated").next().is_none());
}

fn assert_projected_edge(
    edge: Option<inventory_assessment::snapshot::s05::EvidenceEdge<'_>>,
    from: Endpoint<'_>,
    to: Endpoint<'_>,
) {
    assert_eq!(
        edge.map(|edge| (
            edge.from(),
            edge.to(),
            edge.relation(),
            edge.provenance(),
            edge.evidence_keys(),
        )),
        Some((
            from,
            to,
            "links",
            EdgeSource::Model,
            EVIDENCE_KEYS.as_slice(),
        ))
    );
}
