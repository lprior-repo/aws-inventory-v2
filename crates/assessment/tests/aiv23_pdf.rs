#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::maps::graph::{
    CanonicalGraph, GraphError, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::maps::pdf::{
    MAX_MAP_PDF_BYTES, MAX_MAP_PDF_LINES, PdfError, PdfLimits, PdfPublication, render_pdf,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, Kind, Region, ResourceId, ResourceKey};
use sha2::Digest;
use std::error::Error;
#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;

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
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: period.saturating_add(1),
        confidence_permille: 1000,
        amount_basis: AmountBasis::KnownZero,
    })?;
    let reference = EvidenceReference::from_bytes(sha2::Sha256::digest(b"snapshot").into());
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"map.graph",
            rule_version: b"v1",
            subject_key: b"i-12345678",
            evidence_source: source,
            evidence_reference: reference,
            period,
            envelope,
        },
    )?)
}

fn ensure(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    aiv_common::expect(condition, message)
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

fn page_text_rows(stream: &[u8]) -> Result<Vec<(String, bool)>, Box<dyn Error>> {
    let resolved_stream = std::str::from_utf8(stream)?;
    let mut rows = Vec::new();
    for operator in resolved_stream.split(" Tj\n") {
        let Some(text_start) = operator.rfind("\n(") else {
            continue;
        };
        let inner_text_start = text_start
            .checked_add(2)
            .ok_or("PDF text offset overflow")?;
        let text = operator
            .get(inner_text_start..)
            .ok_or("PDF text operand missing")?
            .strip_suffix(')')
            .ok_or("PDF text operand terminator missing")?;
        let bytes = text.as_bytes();
        let mut decoded = Vec::new();
        decoded
            .try_reserve_exact(bytes.len())
            .map_err(|_| "PDF text allocation failed")?;
        let mut index = 0usize;
        while index < bytes.len() {
            let byte = *bytes.get(index).ok_or("PDF text byte missing")?;
            index = index.checked_add(1).ok_or("PDF text index overflow")?;
            if byte != b'\\' {
                decoded.push(byte);
                continue;
            }
            let escaped = *bytes.get(index).ok_or("PDF escape missing")?;
            index = index.checked_add(1).ok_or("PDF text index overflow")?;
            match escaped {
                b'(' | b')' | b'\\' => decoded.push(escaped),
                b'0'..=b'7' => {
                    let second = *bytes.get(index).ok_or("PDF octal escape truncated")?;
                    let third = *bytes
                        .get(index.checked_add(1).ok_or("PDF text index overflow")?)
                        .ok_or("PDF octal escape truncated")?;
                    if !(b'0'..=b'7').contains(&second) || !(b'0'..=b'7').contains(&third) {
                        return Err("invalid PDF octal escape".into());
                    }
                    let value = usize::from(escaped)
                        .checked_sub(usize::from(b'0'))
                        .and_then(|high| high.checked_mul(64))
                        .and_then(|high| {
                            usize::from(second)
                                .checked_sub(usize::from(b'0'))
                                .and_then(|middle| middle.checked_mul(8))
                                .and_then(|middle| high.checked_add(middle))
                        })
                        .and_then(|value| {
                            usize::from(third)
                                .checked_sub(usize::from(b'0'))
                                .and_then(|low| value.checked_add(low))
                        })
                        .and_then(|value| u8::try_from(value).ok())
                        .ok_or("PDF octal value overflow")?;
                    decoded.push(value);
                    index = index.checked_add(2).ok_or("PDF text index overflow")?;
                }
                _ => return Err("unsupported PDF string escape".into()),
            }
        }
        rows.push((
            String::from_utf8(decoded)?,
            operator.contains("0.322 0.400 0.478 rg\n/F2 9 Tf\n"),
        ));
    }
    Ok(rows)
}

fn logical_pdf_text(pdf: &[u8]) -> Result<String, Box<dyn Error>> {
    Ok(page_text_rows(page_stream(pdf)?)?.into_iter().fold(
        String::new(),
        |mut output, (text, _)| {
            output.push_str(&text);
            output
        },
    ))
}

fn page_stream(pdf: &[u8]) -> Result<&[u8], Box<dyn Error>> {
    let header = b"<< /Length ";
    let start = pdf
        .windows(header.len())
        .position(|window| window == header)
        .ok_or("page stream length missing")?
        .checked_add(header.len())
        .ok_or("page stream offset overflow")?;
    let marker = b" >>\nstream\n";
    let marker_offset = pdf
        .get(start..)
        .and_then(|tail| {
            tail.windows(marker.len())
                .position(|window| window == marker)
        })
        .ok_or("page stream marker missing")?;
    let length_end = start
        .checked_add(marker_offset)
        .ok_or("page stream length range overflow")?;
    let declared = std::str::from_utf8(
        pdf.get(start..length_end)
            .ok_or("page stream length missing")?,
    )?
    .parse::<usize>()?;
    let body_start = start
        .checked_add(marker_offset)
        .and_then(|offset| offset.checked_add(marker.len()))
        .ok_or("page stream body offset overflow")?;
    let body_end = body_start
        .checked_add(declared)
        .ok_or("page stream end overflow")?;
    let body = pdf
        .get(body_start..body_end)
        .ok_or("page stream truncated")?;
    ensure(
        pdf.get(body_end..)
            .is_some_and(|tail| tail.starts_with(b"endstream")),
        "declared stream length does not end at endstream",
    )?;
    Ok(body)
}

#[test]
fn public_map_pdf_matches_svg_identity_and_rejects_after_success_without_stale_bytes()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("i-12345678")?, key("i-87654321")?];
    let canonical = graph(&nodes)?;
    let bytes = render_pdf(&canonical, PdfLimits::maximum())?;
    let text = logical_pdf_text(&bytes)?;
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
        text.contains("123456789012 / us-east-1 / aws::ec2::Instance")
            && text.contains("i-12345678"),
        "resource details missing after line wrapping",
    )?;
    ensure(
        bytes
            .windows(b"/Count 1".len())
            .any(|window| window == b"/Count 1"),
        "PDF page count missing",
    )?;
    ensure(
        bytes
            .windows(b"/MediaBox [0 0 842 595]".len())
            .any(|window| window == b"/MediaBox [0 0 842 595]"),
        "map PDF must use bounded landscape page geometry",
    )?;
    ensure(
        bytes
            .windows(b"(NODE ".len())
            .any(|window| window == b"(NODE "),
        "resource labels must remain ordinary PDF text",
    )?;
    ensure(
        bytes
            .windows(b" re B Q\n".len())
            .any(|window| window == b" re B Q\n"),
        "resource node should be emitted as a native PDF rectangle",
    )?;
    ensure(
        !bytes
            .windows(b"0.322 0.400 0.478 rg\n/F2 9 Tf\n(NODE ".len())
            .any(|window| window == b"0.322 0.400 0.478 rg\n/F2 9 Tf\n(NODE "),
        "ordinary resource label must not receive evidence styling",
    )?;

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
    let rejection = publication.replace(
        &oversized,
        PdfLimits::new(one_byte_short, MAX_MAP_PDF_LINES)?,
    );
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
    publication.replace(&oversized, PdfLimits::new(required, MAX_MAP_PDF_LINES)?)?;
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
fn landscape_map_text_uses_visible_page_baselines_and_exact_stream_length()
-> Result<(), Box<dyn Error>> {
    let nodes = [key(&"x".repeat(3000))?];
    let evidence = [finding(b"source-a", 0)?];
    let canonical = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &evidence,
    })?;
    let bytes = render_pdf(&canonical, PdfLimits::maximum())?;
    let media = b"/MediaBox [0 0 ";
    let media_start = bytes
        .windows(media.len())
        .position(|window| window == media)
        .ok_or("map PDF MediaBox missing")?
        .checked_add(media.len())
        .ok_or("MediaBox offset overflow")?;
    let media_end = bytes
        .get(media_start..)
        .and_then(|tail| tail.iter().position(|byte| *byte == b']'))
        .and_then(|offset| media_start.checked_add(offset))
        .ok_or("MediaBox dimensions truncated")?;
    let dimensions = std::str::from_utf8(
        bytes
            .get(media_start..media_end)
            .ok_or("MediaBox dimensions missing")?,
    )?;
    let mut inner_dimensions = dimensions.split_whitespace();
    let width = inner_dimensions
        .next()
        .ok_or("MediaBox width missing")?
        .parse::<usize>()?;
    let height = inner_dimensions
        .next()
        .ok_or("MediaBox height missing")?
        .parse::<usize>()?;
    let stream_bytes = page_stream(&bytes)?;
    let stream = std::str::from_utf8(stream_bytes)?;
    let text_rows = page_text_rows(stream_bytes)?;
    let logical_text: String = text_rows
        .iter()
        .fold(String::new(), |mut output, (text, _)| {
            output.push_str(text);
            output
        });
    let node_prefix = "NODE ";
    let node_start = logical_text.find(node_prefix).ok_or("node row missing")?;
    let node_end = logical_text
        .get(node_start..)
        .and_then(|tail| tail.find(" at "))
        .and_then(|offset| node_start.checked_add(offset))
        .ok_or("node location details missing")?;
    let node_details = logical_text
        .get(node_start..node_end)
        .ok_or("node details missing")?;
    ensure(
        node_details.contains("123456789012 / us-east-1 / aws::ec2::Instance / "),
        "complete resource scope was not preserved across chunks",
    )?;
    ensure(
        node_details.contains(&"x".repeat(3000)),
        "complete resource identifier was not preserved across chunks",
    )?;
    let evidence_chunks: Vec<&(String, bool)> = text_rows
        .iter()
        .filter(|(text, styled)| text.starts_with("EVIDENCE ") || *styled)
        .collect();
    ensure(
        !evidence_chunks.is_empty() && evidence_chunks.iter().all(|(_, styled)| *styled),
        "evidence text lost its evidence style",
    )?;
    let emitted_evidence: String = evidence_chunks
        .iter()
        .map(|(text, _)| text.as_str())
        .collect();
    let expected_evidence = evidence_line(0, &evidence[0]);
    ensure(
        emitted_evidence == expected_evidence,
        "complete evidence period and stable identity were not preserved across chunks",
    )?;
    let mut baselines = Vec::new();
    for line in stream.lines().filter(|line| line.ends_with(" Tm")) {
        let mut fields = line.split_whitespace();
        ensure(
            fields.next() == Some("1")
                && fields.next() == Some("0")
                && fields.next() == Some("0")
                && fields.next() == Some("1"),
            "text matrix must use the expected positioning transform",
        )?;
        let x = fields
            .next()
            .ok_or("text x-coordinate missing")?
            .parse::<usize>()?;
        let y = fields
            .next()
            .ok_or("text y-coordinate missing")?
            .parse::<usize>()?;
        ensure(
            x < width && y > 0 && y.checked_add(12).is_some_and(|top| top <= height),
            "text baseline falls outside page MediaBox",
        )?;
        baselines.push(y);
    }
    ensure(
        baselines.len() >= 40,
        "long resource label should occupy the lower page rows",
    )?;
    ensure(
        baselines.len() <= MAX_MAP_PDF_LINES,
        "wrapped text exceeded vertical row capacity",
    )?;
    ensure(
        baselines.last().is_some_and(|baseline| *baseline >= 16),
        "last text baseline falls below the bounded page area",
    )?;
    let next_text_rows: Vec<&str> = stream
        .split(" Tj\n")
        .filter(|row| row.contains(" Tm"))
        .collect();
    ensure(
        baselines.len() == next_text_rows.len(),
        "each visible text row must have an explicit page position",
    )?;
    for row in next_text_rows {
        let text_start = row.rfind('(').ok_or("PDF text string missing")?;
        let visible_text = row
            .get(text_start + 1..)
            .ok_or("PDF text string missing")?
            .strip_suffix(')')
            .ok_or("PDF text string terminator missing")?;
        ensure(
            visible_text.len() <= 72,
            "wrapped label chunk exceeds landscape text width",
        )?;
        let prefix = row
            .get(..text_start)
            .ok_or("PDF text string range invalid")?;
        let matrix = prefix
            .rfind("1 0 0 1 ")
            .ok_or("text row has no explicit visible baseline")?;
        let position = row
            .get(matrix..)
            .ok_or("PDF text position range invalid")?
            .split_whitespace()
            .collect::<Vec<_>>();
        let x = position
            .get(4)
            .ok_or("text x-coordinate missing")?
            .parse::<usize>()?;
        ensure(
            x.checked_add(
                visible_text
                    .chars()
                    .count()
                    .checked_mul(10)
                    .ok_or("text width overflow")?,
            )
            .is_some_and(|right| right <= width),
            "text glyph width exceeds landscape MediaBox",
        )?;
        ensure(
            prefix.contains(" Tm"),
            "text row has no explicit visible baseline",
        )?;
    }
    let required = bytes.len();
    render_pdf(&canonical, PdfLimits::new(required, MAX_MAP_PDF_LINES)?)?;
    let one_short = required.checked_sub(1).ok_or("PDF size underflow")?;
    ensure(
        matches!(
            render_pdf(&canonical, PdfLimits::new(one_short, MAX_MAP_PDF_LINES)?),
            Err(inventory_assessment::maps::pdf::PdfError::OutputLimitExceeded { limit }) if limit == one_short
        ),
        "one-byte-short map PDF limit must reject",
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
        &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::Instance"),
        RelationTargetMode::CanonicalId,
        &[],
        "i-87654321",
        &["aws::ec2::Instance"],
    )?;
    let edges = [ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new("attaches", EdgeSource::Model),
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
    let text = logical_pdf_text(&bytes)?;
    let earlier = evidence.get(1).ok_or("earlier finding missing")?;
    ensure(
        bytes
            .windows(b" 1.5 w ".len())
            .any(|window| window == b" 1.5 w "),
        "map topology should be emitted as a native PDF vector path",
    )?;
    ensure(
        bytes.windows(b" m ".len()).any(|window| window == b" m "),
        "edge source point should be present in the vector path",
    )?;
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
    let text = logical_pdf_text(&bytes)?;
    let styled_rows = page_text_rows(page_stream(&bytes)?)?;
    ensure(
        !styled_rows.is_empty()
            && styled_rows
                .iter()
                .all(|(_, evidence_style)| *evidence_style),
        "every wrapped evidence text chunk must retain evidence styling",
    )?;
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
    ensure(
        bytes
            .windows(b"/F1 3 0 R /F2 4 0 R".len())
            .any(|window| window == b"/F1 3 0 R /F2 4 0 R"),
        "evidence font resource missing",
    )?;
    ensure(
        bytes
            .windows(b"/BaseFont /Courier-Bold".len())
            .any(|window| window == b"/BaseFont /Courier-Bold"),
        "evidence typography must use the semantic evidence face",
    )?;
    Ok(())
}

#[test]
fn duplicate_evidence_observation_is_rejected_for_pdf_input() -> Result<(), Box<dyn Error>> {
    let duplicate = [finding(b"source-a", 0)?, finding(b"source-a", 0)?];
    let rejected = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &[],
        evidence: &duplicate,
    });
    ensure(
        matches!(rejected, Err(GraphError::DuplicateEvidence(_))),
        "duplicate full evidence observation identity must be rejected",
    )?;
    Ok(())
}
