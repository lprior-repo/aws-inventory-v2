use super::*;

#[cfg(test)]
#[test]
fn decoded_resolution_without_endpoint_evidence_cannot_project() -> Result<(), CodecError> {
    let outcome = ReferenceOutcome::decode(RESOLVED_WIRE)?;
    assert!(outcome.edge().is_none());
    let mut damaged = RESOLVED_WIRE.to_vec();
    *damaged.get_mut(5).ok_or(CodecError::Malformed)? = b'/';
    assert_eq!(
        ReferenceOutcome::decode(&damaged),
        Err(CodecError::Endpoint)
    );
    Ok(())
}

#[cfg(test)]
fn observed_text(
    endpoint: Endpoint<'_>,
    text: &str,
) -> Result<Observation, Box<dyn std::error::Error>> {
    use inventory_core::record::{Exclusions, scalar_record};

    Ok(Observation::new(
        endpoint.resource_key()?,
        scalar_record(ValueRef::Text(text))?,
        &Exclusions::none(),
        None,
    )?)
}

#[cfg(test)]
fn records_snapshot(
    entries: &[EndpointEvidence<'_>],
    edges: &ReferenceSection<'_>,
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn std::error::Error>> {
    snapshot_with_coverage(entries, edges, RecordOutcome::Complete)
}

fn snapshot_with_coverage(
    entries: &[EndpointEvidence<'_>],
    edges: &ReferenceSection<'_>,
    coverage: RecordOutcome,
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn std::error::Error>> {
    let header_size = 256;
    let mut file = vec![0; header_size];
    edges.encode(&mut Encoder::new(&mut file))?;
    let edges_frame = snapshot_frame(
        SectionKind::Edges,
        edges.entries().len(),
        header_size,
        &file,
    )?;
    let offset = file.len();
    EndpointEvidenceSet::encode_records(entries, coverage, &mut Encoder::new(&mut file))?;
    let records_frame = snapshot_frame(SectionKind::Records, entries.len(), offset, &file)?;
    use super::super::s06::{AuthorityScope, AuthoritySnapshot};
    let resource_count = u32::try_from(entries.len())?;
    let authority = AuthoritySnapshot {
        resource_count,
        scopes: vec![AuthorityScope {
            outcome: RecordOutcome::Complete,
            members: (0..resource_count).collect(),
            selected_prefixes: Vec::new(),
            generation: 7,
            authority_generation: 7,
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
    let directory = SectionDirectory::build(
        0x70,
        vec![edges_frame, records_frame, authority_frame],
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

#[cfg(test)]
fn snapshot_frame(
    kind: SectionKind,
    count: usize,
    offset: usize,
    file: &[u8],
) -> Result<SectionFrame, Box<dyn std::error::Error>> {
    let bytes = file.get(offset..).ok_or(CodecError::Bound)?;
    Ok(SectionFrame {
        kind,
        version: VERSION,
        codec: SectionCodec::Cbor,
        count: u32::try_from(count)?,
        offset: u64::try_from(offset)?,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

#[cfg(test)]
#[test]
fn section_requires_complete_records_on_every_reload() -> Result<(), Box<dyn std::error::Error>> {
    let outcome = ReferenceOutcome::decode(RESOLVED_WIRE)?;
    let source = outcome.from();
    let to = Endpoint::new(source.account(), source.region(), source.kind(), "y")?;
    let other = Endpoint::new(source.account(), source.region(), source.kind(), "z")?;
    let source_record = observed_text(source, "source")?;
    let target_record = observed_text(to, "match")?;
    let other_record = observed_text(other, "different")?;
    let second_match = observed_text(other, "match")?;
    let records = [
        EndpointEvidence::new(&source_record, &[]),
        EndpointEvidence::new(&target_record, &[]),
        EndpointEvidence::new(&other_record, &[]),
    ];
    let [source_evidence, target_evidence, other_evidence] = records;
    let changed = [
        source_evidence,
        target_evidence,
        EndpointEvidence::new(&second_match, &[]),
    ];
    let broken_observation = observed_text(to, "not-a-match")?;
    let broken = [
        source_evidence,
        EndpointEvidence::new(&broken_observation, &[]),
        other_evidence,
    ];
    let target = Reference::new(
        source.account(),
        source.region(),
        source.kind(),
        RelationTargetMode::SelectedRootText,
        &[],
        "match",
        &[source.kind()],
    )?;
    let candidates = [to, other];
    let alternate = ReferenceOutcome::ambiguous(
        source,
        "selects",
        EdgeSource::Model,
        target.clone(),
        &candidates,
        &["a", "b"],
    )?;
    let invalid_candidates = ReferenceOutcome::ambiguous(
        source,
        "selects",
        EdgeSource::Model,
        target.clone(),
        &[source, to],
        &["a", "b"],
    )?;
    let selected = ReferenceOutcome::resolved(
        source,
        "selects",
        EdgeSource::Model,
        target,
        to,
        &["a", "b"],
    )?;
    let section = ReferenceSection::new(vec![outcome, selected])?;
    let (directory, file) = records_snapshot(&records, &section)?;
    let (broken_directory, broken_file) = records_snapshot(&broken, &section)?;
    for coverage in [
        RecordOutcome::Partial,
        RecordOutcome::Failed,
        RecordOutcome::Unobserved,
    ] {
        let (partial, bytes) = snapshot_with_coverage(&records, &section, coverage)?;
        assert_eq!(
            ReferenceSection::decode_from_snapshot(&partial, &bytes, &records),
            Err(CodecError::Resolution)
        );
    }
    let (ambiguous_directory, ambiguous_file) = records_snapshot(&changed, &section)?;
    let wire = section.encode_to_vec()?;
    assert!(
        ReferenceSection::decode(&wire)?
            .edges_for_evidence("a")
            .next()
            .is_none()
    );
    assert_reloaded_edges(
        &ReferenceSection::decode_from_snapshot(&directory, &file, &records)?,
        source,
        to,
    );
    assert_eq!(
        ReferenceSection::decode_from_snapshot(&broken_directory, &broken_file, &broken),
        Err(CodecError::Resolution)
    );
    assert_reloaded_edges(
        &ReferenceSection::decode_from_snapshot(&directory, &file, &records)?,
        source,
        to,
    );
    let subset = [source_evidence, target_evidence];
    for invalid in [subset.as_slice(), changed.as_slice()] {
        assert_eq!(
            ReferenceSection::decode_from_snapshot(&directory, &file, invalid),
            Err(CodecError::Resolution)
        );
    }
    assert_eq!(
        ReferenceSection::decode_from_snapshot(&ambiguous_directory, &ambiguous_file, &changed),
        Err(CodecError::Resolution)
    );

    let valid = EndpointEvidenceSet::new(&records, &directory, &file)?;
    let ambiguous = EndpointEvidenceSet::new(&changed, &ambiguous_directory, &ambiguous_file)?;
    let ambiguous_wire = alternate.encode_to_vec()?;
    assert_eq!(
        ReferenceOutcome::decode_with_evidence(&ambiguous_wire, &valid),
        Err(CodecError::Resolution)
    );
    assert_eq!(
        ReferenceOutcome::decode_with_evidence(&invalid_candidates.encode_to_vec()?, &ambiguous),
        Err(CodecError::Resolution)
    );
    let reloaded = ReferenceOutcome::decode_with_evidence(&ambiguous_wire, &ambiguous)?;
    let expected: Resolution<'_> = Resolution::Ambiguous(Box::new(candidates));
    assert_eq!(reloaded.claimed_resolution(), &expected);
    assert!(reloaded.edge().is_none());
    Ok(())
}

#[cfg(test)]
fn assert_reloaded_edges(section: &ReferenceSection<'_>, source: Endpoint<'_>, to: Endpoint<'_>) {
    for key in ["a", "b"] {
        let mut edges = section.edges_for_evidence(key);
        for (relation, provenance) in [
            ("links", EdgeSource::ReviewedRule),
            ("selects", EdgeSource::Model),
        ] {
            assert_eq!(
                edges.next().map(|edge| (
                    edge.from(),
                    edge.to(),
                    edge.relation(),
                    edge.provenance(),
                    edge.evidence_keys(),
                )),
                Some((source, to, relation, provenance, ["a", "b"].as_slice()))
            );
        }
        assert!(edges.next().is_none());
    }
    assert!(section.edges_for_evidence("c").next().is_none());
}

#[cfg(test)]
#[test]
fn rejects_same_length_detached_replacements() -> Result<(), Box<dyn std::error::Error>> {
    let outcome = ReferenceOutcome::decode(RESOLVED_WIRE)?;
    let source = outcome.from();
    let to = Endpoint::new(source.account(), source.region(), source.kind(), "y")?;
    let source_record = observed_text(source, "source")?;
    let edited_source = observed_text(source, "edited")?;
    let target_record = observed_text(to, "target")?;
    let target_evidence = EndpointEvidence::new(&target_record, &[]);
    let records = [EndpointEvidence::new(&source_record, &[]), target_evidence];
    let edited_records = [EndpointEvidence::new(&edited_source, &[]), target_evidence];
    let edited_edges = ReferenceSection::new(vec![ReferenceOutcome::resolved(
        source,
        "other",
        EdgeSource::ReviewedRule,
        outcome.target().clone(),
        to,
        &["a", "b"],
    )?])?;
    let edges = ReferenceSection::new(vec![outcome])?;
    let (directory, file) = records_snapshot(&records, &edges)?;
    let first_frame = directory.frames().first().ok_or(CodecError::Bound)?;
    let header_end = usize::try_from(first_frame.offset)?;
    let committed_header = file.get(..header_end).ok_or(CodecError::Bound)?;
    assert_snapshot_edge(&directory, &file, &records, source, to, "links")?;

    for (kind, entries, section, relation) in [
        (SectionKind::Records, &edited_records, &edges, "links"),
        (SectionKind::Edges, &records, &edited_edges, "other"),
    ] {
        let (detached, mut replacement) = records_snapshot(entries, section)?;
        assert_eq!(replacement.len(), file.len());
        for (original, changed) in directory.frames().iter().zip(detached.frames()) {
            assert_eq!(
                *changed,
                SectionFrame {
                    digest: changed.digest,
                    ..*original
                }
            );
            assert_eq!(changed.digest != original.digest, original.kind == kind);
        }
        assert_snapshot_edge(&detached, &replacement, entries, source, to, relation)?;
        replacement
            .get_mut(..header_end)
            .ok_or(CodecError::Bound)?
            .copy_from_slice(committed_header);
        assert_eq!(
            ReferenceSection::decode_from_snapshot(&directory, &replacement, entries),
            Err(CodecError::Resolution)
        );

        assert_eq!(
            ReferenceSection::decode_from_snapshot(&detached, &replacement, entries),
            Err(CodecError::Resolution),
            "{kind:?} replacement validated with a detached directory"
        );
        assert_snapshot_edge(&directory, &file, &records, source, to, "links")?;
    }
    Ok(())
}

#[cfg(test)]
fn assert_snapshot_edge(
    directory: &SectionDirectory,
    file: &[u8],
    records: &[EndpointEvidence<'_>],
    from: Endpoint<'_>,
    to: Endpoint<'_>,
    relation: &str,
) -> Result<(), CodecError> {
    let section = ReferenceSection::decode_from_snapshot(directory, file, records)?;
    let expected = (
        from,
        to,
        relation,
        EdgeSource::ReviewedRule,
        ["a", "b"].as_slice(),
    );
    for key in ["a", "b"] {
        let mut edges = section.edges_for_evidence(key);
        assert_eq!(
            edges.next().map(|edge| (
                edge.from(),
                edge.to(),
                edge.relation(),
                edge.provenance(),
                edge.evidence_keys(),
            )),
            Some(expected)
        );
        assert!(edges.next().is_none());
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn bound_context_must_belong_to_the_committed_observation() -> Result<(), Box<dyn std::error::Error>>
{
    let canonical = ReferenceOutcome::decode(RESOLVED_WIRE)?;
    let source = canonical.from();
    let to = Endpoint::new(source.account(), source.region(), source.kind(), "y")?;
    let source_record = observed_text(source, "source")?;
    let target_record = observed_text(to, "selected")?;
    let bound_root =
        ReferenceTerm::new(RelationTargetMode::BoundContextRootText, &[], "namespace")?;
    let bound_field = ReferenceTerm::new(RelationTargetMode::BoundContextFields, &[1], "owner")?;
    let target = canonical
        .target()
        .clone()
        .with_components(vec![bound_root, bound_field])?;
    let outcome = ReferenceOutcome::resolved(
        source,
        "links",
        EdgeSource::ReviewedRule,
        target,
        to,
        &["a", "b"],
    )?;
    use inventory_core::inventory::Observation;
    use inventory_core::record::Exclusions;

    let source_evidence = EndpointEvidence::new(&source_record, &[]);
    let root_only = Observation::new(
        target_record.key().clone(),
        request_record("namespace", "other")?,
        &Exclusions::none(),
        None,
    )?;
    let field_only = Observation::new(
        target_record.key().clone(),
        request_record("other", "owner")?,
        &Exclusions::none(),
        None,
    )?;
    let foreign = Observation::new(
        source_record.key().clone(),
        request_record("namespace", "owner")?,
        &Exclusions::none(),
        None,
    )?;
    let exact = Observation::new(
        target_record.key().clone(),
        request_record("namespace", "owner")?,
        &Exclusions::none(),
        None,
    )?;
    let root_only = BoundContext::new(&root_only)?;
    let field_only = BoundContext::new(&field_only)?;
    let foreign = BoundContext::new(&foreign)?;
    let exact = BoundContext::new(&exact)?;
    let contexts = [root_only, exact];
    let records = [
        source_evidence,
        EndpointEvidence::new(&target_record, &contexts),
    ];
    let section = ReferenceSection::new(vec![outcome])?;
    let (directory, file) = records_snapshot(&records, &section)?;
    for _ in 0..2 {
        let verified = ReferenceSection::decode_from_snapshot(&directory, &file, &records)?;
        assert_eq!(
            verified
                .edges_for_evidence("a")
                .next()
                .map(|edge| edge.to()),
            Some(to)
        );
    }
    let replaced = [exact, exact];
    let misbound = [root_only, foreign];
    for invalid in [
        replaced.as_slice(),
        misbound.as_slice(),
        std::slice::from_ref(&exact),
    ] {
        let invalid = [
            source_evidence,
            EndpointEvidence::new(&target_record, invalid),
        ];
        assert_eq!(
            ReferenceSection::decode_from_snapshot(&directory, &file, &invalid),
            Err(CodecError::Resolution)
        );
    }
    let split = [root_only, field_only];
    let split_records = [
        source_evidence,
        EndpointEvidence::new(&target_record, &split),
    ];
    let (split_directory, split_file) = records_snapshot(&split_records, &section)?;
    assert_eq!(
        ReferenceSection::decode_from_snapshot(&split_directory, &split_file, &split_records),
        Err(CodecError::Resolution)
    );
    let verified = ReferenceSection::decode_from_snapshot(&directory, &file, &records)?;
    assert_eq!(
        verified
            .edges_for_evidence("a")
            .next()
            .map(|edge| edge.to()),
        Some(to)
    );
    Ok(())
}

#[cfg(test)]
fn request_record(
    root: &str,
    field: &str,
) -> Result<inventory_core::record::Record, Box<dyn std::error::Error>> {
    use inventory_core::record::{KeyRef, RecordBuilder};

    let mut builder = RecordBuilder::new(128, 8, 2)?;
    builder.begin_map(None)?;
    builder.scalar(Some(KeyRef::Field(FieldId::new(1)?)), ValueRef::Text(field))?;
    builder.scalar(Some(KeyRef::Name(SCALAR_ITEM_NAME)), ValueRef::Text(root))?;
    builder.end()?;
    Ok(builder.finish()?)
}

#[cfg(test)]
#[test]
fn same_selector_distinguishes_equal_paths_prefixes_and_root() -> Result<(), CodecError> {
    use RelationTargetMode::{SelectedFields, SelectedRootText};

    let target = Reference::new(
        "123456789012",
        "global",
        "a::b::c",
        SelectedFields,
        &[1],
        "y",
        &["a::b::c"],
    )?;
    let endpoint = Endpoint::new(target.account(), target.region(), target.kind(), "y")?;
    for (mode, path, value, accepted) in [
        (SelectedFields, [1].as_slice(), "y", true),
        (SelectedFields, [1].as_slice(), "z", false),
        (SelectedFields, [1, 2].as_slice(), "y", false),
        (SelectedFields, [1, 2].as_slice(), "z", false),
        (SelectedFields, [2].as_slice(), "z", true),
        (SelectedRootText, [].as_slice(), "z", true),
    ] {
        let term = ReferenceTerm::new(mode, path, value)?;
        let target = target.clone().with_components(vec![term])?;
        let result = ReferenceOutcome::resolved(
            endpoint,
            "links",
            EdgeSource::Model,
            target,
            endpoint,
            &["a"],
        );
        assert_eq!(result.is_ok(), accepted);
    }
    Ok(())
}
