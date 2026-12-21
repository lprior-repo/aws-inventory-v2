use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::pdf::{
    MAX_MAP_PDF_BYTES, PdfError, PdfLimits, PdfPublication, render_pdf,
};
use inventory_assessment::snapshot::s05::{Endpoint, Reference, ReferenceOutcome};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, Kind, Region, ResourceId, ResourceKey};
use sha2::Digest;
use std::error::Error;

fn graph(nodes: &[ResourceKey]) -> Result<CanonicalGraph<'_>, Box<dyn Error>> {
    Ok(CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes,
        edges: &[],
        evidence: &[],
    })?)
}

fn key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn finding(source: &[u8], period: u64) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(
        context,
        CoverageClass::Fresh,
        ReasonCode::None,
        period.saturating_add(1),
        1000,
        AmountBasis::KnownZero,
    )?;
    let reference = EvidenceReference::from_bytes(sha2::Sha256::digest(b"snapshot").into());
    Ok(Finding::new(
        b"map.graph",
        b"v1",
        b"i-12345678",
        source,
        reference,
        period,
        envelope,
    )?)
}

fn ensure(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn evidence_line(index: usize, finding: &Finding) -> String {
    let id = finding.stable_id();
    let encoded: String = id
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!(
        "EVIDENCE {index} period={} stable-id={encoded}",
        finding.period()
    )
}

#[test]
fn public_map_pdf_matches_svg_identity_and_rejects_after_success_without_stale_bytes()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("i-12345678")?, key("i-87654321")?];
    let canonical = graph(&nodes)?;
    let bytes = render_pdf(&canonical, PdfLimits::maximum())?;
    let text = String::from_utf8_lossy(&bytes);
    let svg = inventory_assessment::maps::svg::render_svg(
        &canonical,
        inventory_assessment::maps::svg::RenderLimits::maximum(),
    )?;
    let identity = svg
        .split("id=\"resource-")
        .nth(1)
        .and_then(|tail| tail.split('-').next())
        .ok_or("SVG resource identity missing")?;
    let second_identity = svg
        .split("id=\"resource-")
        .nth(2)
        .and_then(|tail| tail.split('-').next())
        .ok_or("second SVG resource identity missing")?;
    ensure(text.contains(identity), "first SVG identity missing")?;
    ensure(
        text.contains(second_identity),
        "second SVG identity missing",
    )?;
    ensure(
        text.contains("123456789012 / us-east-1 / aws::ec2::Instance / i-12345678"),
        "resource details missing",
    )?;
    ensure(text.contains("/Count 1"), "PDF page count missing")?;

    let empty = graph(&[])?;
    ensure(
        matches!(PdfLimits::new(1024, 0), Err(PdfError::InvalidLimits)),
        "zero page limit must be rejected",
    )?;
    let mut publication = PdfPublication::default();
    publication.replace(&canonical, PdfLimits::maximum())?;
    ensure(publication.bytes().is_some(), "successful render missing")?;
    ensure(
        matches!(
            publication.replace(&canonical, PdfLimits::new(1024, 1)?),
            Err(PdfError::PageLimitExceeded {
                actual: 2,
                limit: 1
            })
        ),
        "page-limit rejection expected",
    )?;
    ensure(
        publication.bytes().is_none(),
        "failed page-limit render retained stale bytes",
    )?;
    let long_nodes = [key("i-12345678")?, key(&"x".repeat(1024))?];
    let oversized = graph(&long_nodes)?;
    publication.replace(&oversized, PdfLimits::maximum())?;
    let required = publication.bytes().ok_or("oversized PDF missing")?.len();
    ensure(
        required > 1024,
        "oversized PDF did not exceed minimum limit",
    )?;
    let one_byte_short = required.checked_sub(1).ok_or("PDF size underflow")?;
    let rejection = publication.replace(&oversized, PdfLimits::new(one_byte_short, 2)?);
    ensure(
        matches!(
            rejection,
            Err(PdfError::OutputLimitExceeded { limit }) if limit == one_byte_short
        ),
        "one-byte-short output limit must reject with the configured limit",
    )?;
    ensure(
        publication.bytes().is_none(),
        "failed output-limit render retained stale bytes",
    )?;
    publication.replace(&oversized, PdfLimits::new(required, 2)?)?;
    ensure(
        publication.bytes().map(<[u8]>::len) == Some(required),
        "exact-size output limit did not recover",
    )?;
    publication.replace(&empty, PdfLimits::maximum())?;
    ensure(
        String::from_utf8_lossy(publication.bytes().ok_or("empty PDF missing")?)
            .contains("EMPTY INVENTORY MAP"),
        "empty map marker missing",
    )?;
    ensure(
        MAX_MAP_PDF_BYTES >= bytes.len(),
        "maximum PDF limit smaller than successful output",
    )?;
    Ok(())
}

#[test]
fn evidence_rows_remain_distinct_from_topology_across_periods() -> Result<(), Box<dyn Error>> {
    let nodes = [key("i-12345678")?, key("i-87654321")?];
    let from = Endpoint::new(
        "123456789012",
        "us-east-1",
        "aws::ec2::Instance",
        "i-12345678",
    )?;
    let to = Endpoint::new(
        "123456789012",
        "us-east-1",
        "aws::ec2::Instance",
        "i-87654321",
    )?;
    let target = Reference::new(
        "123456789012",
        "us-east-1",
        "aws::ec2::Instance",
        RelationTargetMode::CanonicalId,
        &[],
        "i-87654321",
        &["aws::ec2::Instance"],
    )?;
    let edges = [ReferenceOutcome::resolved(
        from,
        "attaches",
        EdgeSource::Model,
        target,
        to,
        &["edge-evidence"],
    )?];
    let evidence = [finding(b"snapshot", 8)?, finding(b"snapshot", 7)?];
    let first_finding = evidence.first().ok_or("first finding missing")?;
    let second_finding = evidence.get(1).ok_or("second finding missing")?;
    ensure(
        first_finding.stable_id() == second_finding.stable_id(),
        "same stable identity expected",
    )?;
    ensure(
        first_finding.observation_key() != second_finding.observation_key(),
        "observation periods should remain distinct",
    )?;

    let canonical = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &evidence,
    })?;
    let bytes = render_pdf(&canonical, PdfLimits::maximum())?;
    let text = String::from_utf8_lossy(&bytes);
    let earlier = evidence.get(1).ok_or("earlier finding missing")?;
    let later = evidence.first().ok_or("later finding missing")?;
    let first_line = evidence_line(0, earlier);
    let second_line = evidence_line(1, later);
    let node = text.find("NODE ").ok_or("node row missing")?;
    let edge = text.find("EDGE ").ok_or("edge row missing")?;
    let first_evidence = text
        .find(first_line.as_str())
        .ok_or("period 7 stable identity missing")?;
    let second_evidence = text
        .find(second_line.as_str())
        .ok_or("period 8 stable identity missing")?;
    ensure(
        node < edge && edge < first_evidence && first_evidence < second_evidence,
        "PDF rows are not in canonical order",
    )?;
    Ok(())
}

#[test]
fn distinct_sources_keep_distinct_public_pdf_identities() -> Result<(), Box<dyn Error>> {
    let evidence = [finding(b"source-b", 0)?, finding(b"source-a", 0)?];
    let first_finding = evidence.first().ok_or("first finding missing")?;
    let second_finding = evidence.get(1).ok_or("second finding missing")?;
    ensure(
        first_finding.observation_key() == second_finding.observation_key(),
        "matching observations expected",
    )?;
    ensure(
        first_finding.stable_id() != second_finding.stable_id(),
        "source-specific stable IDs expected",
    )?;

    let canonical = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &[],
        evidence: &evidence,
    })?;
    let rows = canonical.evidence();
    ensure(rows.len() == 2, "two canonical evidence rows expected")?;
    let bytes = render_pdf(&canonical, PdfLimits::maximum())?;
    let text = String::from_utf8_lossy(&bytes);
    let first_row = rows.first().ok_or("first evidence row missing")?;
    let second_row = rows.get(1).ok_or("second evidence row missing")?;
    let first_line = evidence_line(0, first_row);
    let second_line = evidence_line(1, second_row);
    let first = text
        .find(first_line.as_str())
        .ok_or("first source stable identity missing")?;
    let second = text
        .find(second_line.as_str())
        .ok_or("second source stable identity missing")?;
    ensure(first < second, "source identities are not ordered")?;
    Ok(())
}
