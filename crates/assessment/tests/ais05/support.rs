#![allow(
    dead_code,
    reason = "Integration targets import different subsets of this fixture"
)]

use inventory_assessment::snapshot::s01::{SectionDirectory, SectionKind};
use inventory_assessment::snapshot::s05::{
    BoundContext, CodecError, Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference,
    ReferenceGrants, ReferenceOutcome, ReferenceRelation, ReferenceScope, ReferenceSection,
};
use inventory_assessment::snapshot::s06::{AuthoritySnapshot, RecordOutcome};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation};
use inventory_core::record::{Exclusions, FieldId, RecordBuilder, ValueRef};
use proptest::test_runner::TestCaseError;

#[path = "../../test_support/reference_records.rs"]
mod reference_records;
#[allow(
    unused_imports,
    reason = "Integration targets consume different re-exports"
)]
pub(crate) use reference_records::{
    ACCOUNT, complete_authority, endpoint_evidence, observation_for_endpoint, record_for_term,
    wildcard_grant, write_directory_header,
};
use reference_records::{authority_for, census_digests, committed_file, frame_digest};

pub(crate) const REGION: &str = "us-east-1";
pub(crate) const KIND: &str = "AWS::EC2::Instance";
pub(crate) const OTHER_KIND: &str = "AWS::EC2::Subnet";
pub(crate) const ABSENT_KIND: &str = "AWS::EC2::Volume";

pub(crate) fn endpoint<'a>(id: &'a str) -> Result<Endpoint<'a>, CodecError> {
    Endpoint::new(ACCOUNT, REGION, KIND, id)
}

pub(crate) fn reference<'a>() -> Result<Reference<'a>, CodecError> {
    Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedFields,
        &[101],
        "i-field-value",
        &[KIND, OTHER_KIND],
    )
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

pub(crate) fn reference_with_value(value: &str) -> Result<Reference<'_>, CodecError> {
    Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedFields,
        &[101],
        value,
        &[KIND, OTHER_KIND],
    )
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
    let authority = authority_for(entries)?;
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
    let authority = authority_for(entries)?;
    committed_snapshot_with_authority(entries, grants, edge_count, edge_bytes, Some(&authority))
}

pub(crate) fn legacy_snapshot(
    entries: &[EndpointEvidence<'_>],
    edge_count: u32,
    edge_bytes: &[u8],
) -> Result<(SectionDirectory, Vec<u8>), CodecError> {
    let authority = authority_for(entries)?;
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
    let authority = authority_for(entries)?;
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
        &ReferenceRelation::new(relation, provenance),
        target,
        to,
        &(&records.evidence(entries)?, evidence_keys),
    )?)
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
