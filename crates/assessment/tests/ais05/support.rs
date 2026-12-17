use inventory_assessment::snapshot::s01::{
    MAX_SECTION_BYTES, SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s05::{
    BoundContext, CodecError, Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference,
    ReferenceGrantKey, ReferenceGrants, ReferenceOutcome, ReferenceSection,
};
use inventory_assessment::snapshot::s06::{
    AuthorityScope, AuthoritySnapshot, MAX_SCOPE_MEMBERS, RecordOutcome,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::EdgeSource;
use inventory_core::inventory::Observation;
use inventory_core::record::{Exclusions, FieldId, Record, RecordBuilder, ValueRef};
use proptest::test_runner::TestCaseError;
use sha2::{Digest, Sha256};

pub(crate) const ACCOUNT: &str = "123456789012";
pub(crate) const REGION: &str = "us-east-1";
pub(crate) const KIND: &str = "AWS::EC2::Instance";
pub(crate) const OTHER_KIND: &str = "AWS::EC2::Subnet";
pub(crate) const ABSENT_KIND: &str = "AWS::EC2::Volume";

pub(crate) fn endpoint<'a>(id: &'a str) -> Result<Endpoint<'a>, CodecError> {
    Endpoint::new(ACCOUNT, REGION, KIND, id)
}

pub(crate) fn reference<'a>() -> Result<Reference<'a>, CodecError> {
    Reference::new(
        ACCOUNT,
        REGION,
        KIND,
        RelationTargetMode::SelectedFields,
        &[101],
        "i-field-value",
        &[KIND, OTHER_KIND],
    )
}

pub(crate) fn record_for_term(
    mode: RelationTargetMode,
    path: &[u32],
    value: &str,
) -> Result<Record, Box<dyn std::error::Error>> {
    let mut builder = RecordBuilder::new(4096, 32, 10)?;
    builder.begin_map(None)?;
    if mode == RelationTargetMode::SelectedRootText || path.is_empty() {
        builder.scalar(
            Some(inventory_core::record::KeyRef::Name("$")),
            ValueRef::Text(value),
        )?;
    } else {
        for field in path.iter().take(path.len().saturating_sub(1)) {
            builder.begin_map(Some(inventory_core::record::KeyRef::Field(FieldId::new(
                *field,
            )?)))?;
        }
        if let Some(field) = path.last() {
            builder.scalar(
                Some(inventory_core::record::KeyRef::Field(FieldId::new(*field)?)),
                ValueRef::Text(value),
            )?;
            for _ in 0..path.len().saturating_sub(1) {
                builder.end()?;
            }
        }
    }
    builder.end()?;
    Ok(builder.finish()?)
}

pub(crate) fn observation<'a>(
    id: &'a str,
    value: &str,
) -> Result<Observation, Box<dyn std::error::Error>> {
    observation_for_endpoint(endpoint(id)?, &reference_with_value(value)?)
}

pub(crate) fn observation_with_fields(
    id: &str,
    fields: &[(u32, &str)],
) -> Result<Observation, Box<dyn std::error::Error>> {
    let mut builder = RecordBuilder::new(4096, 32, 10)?;
    builder.begin_map(None)?;
    for (field, value) in fields {
        builder.scalar(
            Some(inventory_core::record::KeyRef::Field(FieldId::new(*field)?)),
            ValueRef::Text(value),
        )?;
    }
    builder.end()?;
    let endpoint = endpoint(id)?;
    Ok(Observation::new(
        endpoint.resource_key()?,
        builder.finish()?,
        &Exclusions::none(),
        None,
    )?)
}

pub(crate) fn observation_for_endpoint(
    endpoint: Endpoint<'_>,
    target: &Reference<'_>,
) -> Result<Observation, Box<dyn std::error::Error>> {
    let term = target.components().first();
    let (mode, path, value) = term.map_or((target.mode(), target.path(), target.value()), |term| {
        (term.mode(), term.path(), term.value())
    });
    let record = record_for_term(mode, path, value)?;
    Ok(Observation::new(
        endpoint.resource_key()?,
        record,
        &Exclusions::none(),
        None,
    )?)
}

pub(crate) fn reference_with_value(value: &str) -> Result<Reference<'_>, CodecError> {
    Reference::new(
        ACCOUNT,
        REGION,
        KIND,
        RelationTargetMode::SelectedFields,
        &[101],
        value,
        &[KIND, OTHER_KIND],
    )
}

pub(crate) fn complete_authority(entry_count: usize) -> Result<AuthoritySnapshot, CodecError> {
    if entry_count > MAX_SCOPE_MEMBERS {
        return Err(CodecError::Bound);
    }
    let resource_count = u32::try_from(entry_count).map_err(|_| CodecError::Bound)?;
    Ok(AuthoritySnapshot {
        resource_count,
        scopes: vec![AuthorityScope {
            outcome: RecordOutcome::Complete,
            members: (0..resource_count).collect(),
            selected_prefixes: Vec::new(),
            generation: 7,
            authority_generation: 7,
            observed_sweep_ids: vec![[0x11; 16]],
            completed_sweep_ids: vec![[0x11; 16]],
            missing_complete: 0,
        }],
        parent_links: Vec::new(),
        retirement_members: Vec::new(),
    })
}

pub(crate) fn wildcard_grant(
    from: Endpoint<'_>,
    relation: &str,
    provenance: EdgeSource,
    target: &Reference<'_>,
) -> Result<ReferenceGrants<'static>, CodecError> {
    let count = u32::try_from(target.candidate_kinds().len()).map_err(|_| CodecError::Bound)?;
    let kind_mask = 1_u64
        .checked_shl(count)
        .map_or(u64::MAX, |next| next.saturating_sub(1));
    Ok(ReferenceGrants {
        key: ReferenceGrantKey::new(from, relation, provenance, target)?,
        kind_mask,
        expected: &[None],
    })
}

pub(crate) fn wildcard_for(
    claim: &ReferenceOutcome<'_>,
) -> Result<ReferenceGrants<'static>, CodecError> {
    wildcard_grant(
        claim.from(),
        claim.relation(),
        claim.provenance(),
        claim.target(),
    )
}

fn census_digests(directory: &SectionDirectory) -> Result<[[u8; 32]; 2], CodecError> {
    Ok([
        frame_digest(directory, SectionKind::Records)?,
        frame_digest(directory, SectionKind::Authority)?,
    ])
}

fn frame_digest(directory: &SectionDirectory, kind: SectionKind) -> Result<[u8; 32], CodecError> {
    directory
        .frames()
        .iter()
        .find(|frame| frame.kind == kind)
        .map(|frame| frame.digest)
        .ok_or(CodecError::Resolution)
}

pub(crate) struct SnapshotPins {
    census: [[u8; 32]; 2],
    edges: [u8; 32],
}

impl SnapshotPins {
    pub(crate) fn new(directory: &SectionDirectory) -> Result<Self, CodecError> {
        Ok(Self {
            census: census_digests(directory)?,
            edges: frame_digest(directory, SectionKind::Edges)?,
        })
    }

    pub(crate) fn reload<'a>(
        &self,
        directory: &SectionDirectory,
        file: &'a [u8],
        entries: &[EndpointEvidence<'_>],
    ) -> Result<ReferenceSection<'a>, CodecError> {
        ReferenceSection::decode_from_snapshot_with_grants(
            directory,
            file,
            entries,
            &self.census,
            &self.edges,
        )
    }
}

pub(crate) struct CommittedRecords {
    directory: SectionDirectory,
    file: Vec<u8>,
    census: [[u8; 32]; 2],
}

impl CommittedRecords {
    pub(crate) fn evidence<'a>(
        &'a self,
        entries: &'a [EndpointEvidence<'a>],
    ) -> Result<EndpointEvidenceSet<'a>, CodecError> {
        EndpointEvidenceSet::new_with_grants(entries, &self.directory, &self.file, &self.census)
    }
}

pub(crate) fn committed(
    entries: &[EndpointEvidence<'_>],
    grants: &[ReferenceGrants<'_>],
) -> Result<CommittedRecords, CodecError> {
    let authority = complete_authority(entries.len())?;
    let (directory, file) = committed_file(
        entries,
        RecordOutcome::Complete,
        Some(grants),
        None,
        Some(&authority),
    )?;
    let census = census_digests(&directory)?;
    Ok(CommittedRecords {
        directory,
        file,
        census,
    })
}

pub(crate) fn committed_snapshot(
    entries: &[EndpointEvidence<'_>],
    grants: &[ReferenceGrants<'_>],
    edge_count: u32,
    edge_bytes: &[u8],
) -> Result<(SectionDirectory, Vec<u8>), CodecError> {
    let authority = complete_authority(entries.len())?;
    committed_snapshot_with_authority(entries, grants, edge_count, edge_bytes, Some(&authority))
}

pub(crate) fn legacy_snapshot(
    entries: &[EndpointEvidence<'_>],
    edge_count: u32,
    edge_bytes: &[u8],
) -> Result<(SectionDirectory, Vec<u8>), CodecError> {
    let authority = complete_authority(entries.len())?;
    committed_file(
        entries,
        RecordOutcome::Complete,
        None,
        Some((edge_count, edge_bytes)),
        Some(&authority),
    )
}

pub(crate) fn committed_snapshot_with_coverage(
    entries: &[EndpointEvidence<'_>],
    grants: &[ReferenceGrants<'_>],
    edge_count: u32,
    edge_bytes: &[u8],
    coverage: RecordOutcome,
) -> Result<(SectionDirectory, Vec<u8>), CodecError> {
    let authority = complete_authority(entries.len())?;
    committed_file(
        entries,
        coverage,
        Some(grants),
        Some((edge_count, edge_bytes)),
        Some(&authority),
    )
}

pub(crate) fn committed_snapshot_with_authority(
    entries: &[EndpointEvidence<'_>],
    grants: &[ReferenceGrants<'_>],
    edge_count: u32,
    edge_bytes: &[u8],
    authority: Option<&AuthoritySnapshot>,
) -> Result<(SectionDirectory, Vec<u8>), CodecError> {
    committed_file(
        entries,
        RecordOutcome::Complete,
        Some(grants),
        Some((edge_count, edge_bytes)),
        authority,
    )
}

fn committed_file(
    entries: &[EndpointEvidence<'_>],
    coverage: RecordOutcome,
    grants: Option<&[ReferenceGrants<'_>]>,
    edges: Option<(u32, &[u8])>,
    authority: Option<&AuthoritySnapshot>,
) -> Result<(SectionDirectory, Vec<u8>), CodecError> {
    const SECTION_OFFSET: usize = 256;
    const RECORDS_REQUIRED: u8 = 1 << 6;
    const EDGES_REQUIRED: u8 = 1 << 4;
    const AUTHORITY_REQUIRED: u8 = 1 << 5;
    let mut file = vec![0; SECTION_OFFSET];
    let mut encoder = minicbor::Encoder::new(&mut file);
    if let Some(grants) = grants {
        EndpointEvidenceSet::encode_records_with_grants(entries, coverage, grants, &mut encoder)?;
    } else {
        EndpointEvidenceSet::encode_records(entries, coverage, &mut encoder)?;
    }
    let count = u32::try_from(entries.len()).map_err(|_| CodecError::Bound)?;
    let mut frames = Vec::with_capacity(3);
    frames.push(section_frame(
        SectionKind::Records,
        count,
        SECTION_OFFSET,
        &file,
    )?);
    let mut required = RECORDS_REQUIRED;
    if let Some((count, bytes)) = edges {
        frames.push(append_section(&mut file, SectionKind::Edges, count, bytes)?);
        required |= EDGES_REQUIRED;
    }
    if let Some(authority) = authority {
        let count = u32::try_from(authority.scopes.len()).map_err(|_| CodecError::Bound)?;
        let bytes = authority.encode().map_err(|_| CodecError::Encode)?;
        frames.push(append_section(
            &mut file,
            SectionKind::Authority,
            count,
            &bytes,
        )?);
        required |= AUTHORITY_REQUIRED;
    }
    let length = u64::try_from(file.len()).map_err(|_| CodecError::Bound)?;
    let directory =
        SectionDirectory::build(required, frames, length).map_err(|_| CodecError::Resolution)?;
    write_directory_header(&directory, &mut file)?;
    Ok((directory, file))
}

fn append_section(
    file: &mut Vec<u8>,
    kind: SectionKind,
    count: u32,
    bytes: &[u8],
) -> Result<SectionFrame, CodecError> {
    if u64::try_from(bytes.len()).map_err(|_| CodecError::Bound)? > MAX_SECTION_BYTES {
        return Err(CodecError::Bound);
    }
    let start = file.len();
    file.try_reserve(bytes.len())
        .map_err(|_| CodecError::Bound)?;
    file.extend_from_slice(bytes);
    section_frame(kind, count, start, file)
}

fn section_frame(
    kind: SectionKind,
    count: u32,
    start: usize,
    file: &[u8],
) -> Result<SectionFrame, CodecError> {
    let bytes = file.get(start..).ok_or(CodecError::Bound)?;
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count,
        offset: u64::try_from(start).map_err(|_| CodecError::Bound)?,
        length: u64::try_from(bytes.len()).map_err(|_| CodecError::Bound)?,
        digest: Sha256::digest(bytes).into(),
    })
}

pub(crate) fn write_directory_header(
    directory: &SectionDirectory,
    file: &mut [u8],
) -> Result<(), CodecError> {
    let header = directory.encode().map_err(|_| CodecError::Encode)?;
    file.get_mut(..header.len())
        .ok_or(CodecError::Bound)?
        .copy_from_slice(&header);
    Ok(())
}

pub(crate) fn resolved_outcome_for<'a>(
    from: Endpoint<'a>,
    relation: &'a str,
    provenance: EdgeSource,
    target: Reference<'a>,
    to: Endpoint<'a>,
    evidence_keys: &[&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let observation = observation_for_endpoint(to, &target)?;
    let context = [BoundContext::new(&observation)?];
    let target_entry = EndpointEvidence::new(&observation, &context);
    let source;
    let pair;
    let entries: &[EndpointEvidence<'_>] = if from == to {
        std::slice::from_ref(&target_entry)
    } else {
        let record = inventory_core::record::scalar_record(ValueRef::Text("source"))?;
        source = Observation::new(from.resource_key()?, record, &Exclusions::none(), None)?;
        let source_entry = EndpointEvidence::new(&source, &[]);
        pair = if from < to {
            [source_entry, target_entry]
        } else {
            [target_entry, source_entry]
        };
        &pair
    };
    let grants = [wildcard_grant(from, relation, provenance, &target)?];
    let records = committed(entries, &grants)?;
    Ok(ReferenceOutcome::resolved_with_evidence(
        from,
        relation,
        provenance,
        target,
        to,
        &records.evidence(entries)?,
        evidence_keys,
    )?)
}

pub(crate) fn endpoint_evidence<'a>(
    observation: &'a Observation,
    contexts: &'a [BoundContext<'a>],
) -> EndpointEvidence<'a> {
    EndpointEvidence::new(observation, contexts)
}

pub(crate) fn resolved_outcome<'a>() -> Result<ReferenceOutcome<'a>, CodecError> {
    resolved_outcome_for(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        reference()?,
        endpoint("i-target")?,
        &["evidence-a", "evidence-b"],
    )
    .map_err(|_| CodecError::Resolution)
}
pub(crate) struct OutcomeLayout {
    pub(crate) status: usize,
    pub(crate) resolution: (usize, usize),
    pub(crate) evidence: (usize, usize),
}

fn span(decoder: &mut minicbor::Decoder<'_>) -> Result<(usize, usize), Box<dyn std::error::Error>> {
    let start = decoder.position();
    decoder.skip()?;
    let end = decoder.position();
    Ok((start, end))
}

pub(crate) fn outcome_layout(bytes: &[u8]) -> Result<OutcomeLayout, Box<dyn std::error::Error>> {
    let mut decoder = minicbor::Decoder::new(bytes);
    if decoder.array()? != Some(8) {
        return Err("outcome is not an 8-array".into());
    }
    decoder.u8()?;
    let status = decoder.position();
    decoder.u8()?;
    span(&mut decoder)?;
    span(&mut decoder)?;
    decoder.u8()?;
    span(&mut decoder)?;
    let resolution = span(&mut decoder)?;
    let evidence = span(&mut decoder)?;
    if decoder.position() != bytes.len() {
        return Err("outcome layout has trailing data".into());
    }
    Ok(OutcomeLayout {
        status,
        resolution,
        evidence,
    })
}

pub(crate) fn occurrences(haystack: &[u8], needle: &[u8]) -> Vec<usize> {
    haystack
        .windows(needle.len())
        .enumerate()
        .filter_map(|(index, window)| (window == needle).then_some(index))
        .collect()
}

pub(crate) fn replace_at(
    bytes: &[u8],
    start: usize,
    replacement: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let end = start
        .checked_add(replacement.len())
        .ok_or("replacement range overflow")?;
    let mut out = bytes.to_vec();
    out.get_mut(start..end)
        .ok_or("replacement range out of bounds")?
        .copy_from_slice(replacement);
    Ok(out)
}

pub(crate) fn replace_occurrence(
    bytes: &[u8],
    needle: &[u8],
    replacement: &[u8],
    index: usize,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    if needle.len() != replacement.len() {
        return Err("replacement must preserve encoded length".into());
    }
    let positions = occurrences(bytes, needle);
    let start = *positions.get(index).ok_or("needle occurrence missing")?;
    replace_at(bytes, start, replacement)
}

pub(crate) fn swap_occurrences(
    bytes: &[u8],
    left: &[u8],
    right: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    if left.len() != right.len() {
        return Err("swap must preserve encoded length".into());
    }
    let left_positions = occurrences(bytes, left);
    let right_positions = occurrences(bytes, right);
    let left_at = *left_positions.first().ok_or("left occurrence missing")?;
    let right_at = *right_positions.first().ok_or("right occurrence missing")?;
    let left_end = left_at
        .checked_add(left.len())
        .ok_or("left range overflow")?;
    let right_end = right_at
        .checked_add(right.len())
        .ok_or("right range overflow")?;
    let mut out = bytes.to_vec();
    out.get_mut(left_at..left_end)
        .ok_or("left range out of bounds")?
        .copy_from_slice(right);
    out.get_mut(right_at..right_end)
        .ok_or("right range out of bounds")?
        .copy_from_slice(left);
    Ok(out)
}

pub(crate) fn prop_failure(error: impl std::fmt::Display) -> TestCaseError {
    TestCaseError::fail(error.to_string())
}

pub(crate) fn lookup<'a>(values: &[&'a str], index: usize) -> Result<&'a str, TestCaseError> {
    values
        .get(index)
        .copied()
        .ok_or_else(|| prop_failure("fixture index missing"))
}

pub(crate) const ACCOUNTS: [&str; 3] = ["123456789012", "210987654321", "000000000000"];
pub(crate) const REGIONS: [&str; 4] = ["us-east-1", "eu-west-1", "global", "ap-southeast-2"];
pub(crate) const RELATIONS: [&str; 3] = ["attached-to", "in-zone:1", "uses_rule.a_b"];

pub(crate) fn test_mode(code: u8) -> RelationTargetMode {
    match code {
        0 => RelationTargetMode::SelectedFields,
        1 => RelationTargetMode::SelectedRootText,
        2 => RelationTargetMode::BoundContextFields,
        3 => RelationTargetMode::BoundContextRootText,
        _ => RelationTargetMode::CanonicalId,
    }
}

pub(crate) fn test_provenance(code: u8) -> EdgeSource {
    match code {
        0 => EdgeSource::Model,
        1 => EdgeSource::ReviewedRule,
        _ => EdgeSource::InferredExact,
    }
}

pub(crate) fn encode_with_provenance(code: u8) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    {
        let mut encoder = minicbor::Encoder::new(&mut out);
        encoder.array(8)?;
        encoder.u8(1)?;
        encoder.u8(1)?;
        encoder.array(4)?;
        encoder.str(ACCOUNT)?;
        encoder.str(REGION)?;
        encoder.str(KIND)?;
        encoder.str("i-source")?;
        encoder.str("attached-to")?;
        encoder.u8(code)?;
        encoder.array(7)?;
        encoder.str(ACCOUNT)?;
        encoder.str(REGION)?;
        encoder.str(KIND)?;
        encoder.u8(0)?;
        encoder.array(1)?;
        encoder.u32(101)?;
        encoder.str("i-field-value")?;
        encoder.array(2)?;
        encoder.str(KIND)?;
        encoder.str(OTHER_KIND)?;
        encoder.array(1)?;
        encoder.array(4)?;
        encoder.str(ACCOUNT)?;
        encoder.str(REGION)?;
        encoder.str(KIND)?;
        encoder.str("i-target")?;
        encoder.array(1)?;
        encoder.str("evidence-a")?;
    }
    Ok(out)
}
