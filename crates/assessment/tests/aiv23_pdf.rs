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
    assert!(text.contains(identity));
    assert!(text.contains(second_identity));
    assert!(text.contains("123456789012 / us-east-1 / aws::ec2::Instance / i-12345678"));
    assert!(text.contains("/Count 1"));

    let empty = graph(&[])?;
    assert!(matches!(
        PdfLimits::new(1024, 0),
        Err(PdfError::InvalidLimits)
    ));
    let mut publication = PdfPublication::default();
    publication.replace(&canonical, PdfLimits::maximum())?;
    assert!(publication.bytes().is_some());
    assert!(matches!(
        publication.replace(&canonical, PdfLimits::new(1024, 1)?),
        Err(PdfError::PageLimitExceeded {
            actual: 2,
            limit: 1
        })
    ));
    assert!(publication.bytes().is_none());
    let long_nodes = [key("i-12345678")?, key(&"x".repeat(1024))?];
    let oversized = graph(&long_nodes)?;
    publication.replace(&oversized, PdfLimits::maximum())?;
    let required = publication.bytes().ok_or("oversized PDF missing")?.len();
    assert!(required > 1024);
    let one_byte_short = required.checked_sub(1).ok_or("PDF size underflow")?;
    assert!(matches!(
        publication.replace(&oversized, PdfLimits::new(one_byte_short, 2)?),
        Err(PdfError::OutputLimitExceeded {
            limit: one_byte_short
        })
    ));
    assert!(publication.bytes().is_none());
    publication.replace(&oversized, PdfLimits::new(required, 2)?)?;
    assert_eq!(publication.bytes().map(<[u8]>::len), Some(required));
    publication.replace(&empty, PdfLimits::maximum())?;
    assert!(
        String::from_utf8_lossy(publication.bytes().ok_or("empty PDF missing")?)
            .contains("EMPTY INVENTORY MAP")
    );
    assert!(MAX_MAP_PDF_BYTES >= bytes.len());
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
    assert_eq!(evidence[0].stable_id(), evidence[1].stable_id());
    assert_ne!(evidence[0].observation_key(), evidence[1].observation_key());

    let canonical = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &evidence,
    })?;
    let bytes = render_pdf(&canonical, PdfLimits::maximum())?;
    let text = String::from_utf8_lossy(&bytes);
    let first_line = evidence_line(0, &evidence[1]);
    let second_line = evidence_line(1, &evidence[0]);
    let node = text.find("NODE ").ok_or("node row missing")?;
    let edge = text.find("EDGE ").ok_or("edge row missing")?;
    let first_evidence = text
        .find(first_line.as_str())
        .ok_or("period 7 stable identity missing")?;
    let second_evidence = text
        .find(second_line.as_str())
        .ok_or("period 8 stable identity missing")?;
    assert!(node < edge && edge < first_evidence && first_evidence < second_evidence);
    Ok(())
}

#[test]
fn distinct_sources_keep_distinct_public_pdf_identities() -> Result<(), Box<dyn Error>> {
    let evidence = [finding(b"source-b", 0)?, finding(b"source-a", 0)?];
    assert_eq!(evidence[0].observation_key(), evidence[1].observation_key());
    assert_ne!(evidence[0].stable_id(), evidence[1].stable_id());

    let canonical = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &[],
        evidence: &evidence,
    })?;
    let rows = canonical.evidence();
    assert_eq!(rows.len(), 2);
    let bytes = render_pdf(&canonical, PdfLimits::maximum())?;
    let text = String::from_utf8_lossy(&bytes);
    let first_line = evidence_line(0, &rows[0]);
    let second_line = evidence_line(1, &rows[1]);
    let first = text
        .find(first_line.as_str())
        .ok_or("first source stable identity missing")?;
    let second = text
        .find(second_line.as_str())
        .ok_or("second source stable identity missing")?;
    assert!(first < second);
    Ok(())
}
