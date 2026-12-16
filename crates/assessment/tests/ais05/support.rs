use inventory_assessment::snapshot::s05::{CodecError, Endpoint, Reference, ReferenceOutcome};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::EdgeSource;
use proptest::test_runner::TestCaseError;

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

pub(crate) fn resolved_outcome<'a>() -> Result<ReferenceOutcome<'a>, CodecError> {
    ReferenceOutcome::resolved(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        reference()?,
        endpoint("i-target")?,
        &["evidence-a", "evidence-b"],
    )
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
