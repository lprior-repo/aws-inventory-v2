#[path = "pdf/decision.rs"]
mod decision;

use super::graph::CanonicalGraph;
use super::layout::{LayoutError, layout_graph};
use crate::maps::svg::identity::node_identity_id;
use crate::report::pdf::{
    PdfError as EncoderError,
    content::{pdf_text_bounded, split_normalized},
    encode::{PdfVector, StyledPdfLine, encode_document_with_page_size},
};
use std::fmt::Write as FmtWrite;

pub const MAX_MAP_PDF_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_MAP_PDF_LINES: usize = 48;
const MAX_MAP_PAGE_LINES: usize = 48;
const MAX_MAP_TEXT_CHARS: usize = 72;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdfLimits {
    max_bytes: usize,
    max_lines: usize,
}

impl PdfLimits {
    pub fn new(max_bytes: usize, max_lines: usize) -> Result<Self, PdfError> {
        if !decision::limits_valid(max_bytes, max_lines) {
            return Err(PdfError::InvalidLimits);
        }
        Ok(Self {
            max_bytes,
            max_lines,
        })
    }

    #[must_use]
    pub const fn maximum() -> Self {
        Self {
            max_bytes: MAX_MAP_PDF_BYTES,
            max_lines: MAX_MAP_PDF_LINES,
        }
    }
}

impl Default for PdfLimits {
    fn default() -> Self {
        Self::maximum()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PdfError {
    #[error("map PDF limits are outside supported bounds")]
    InvalidLimits,
    #[error("map PDF page requires {actual} lines; limit is {limit}")]
    PageLimitExceeded { actual: usize, limit: usize },
    #[error("map PDF scene exceeds its node, edge, or evidence bound")]
    SceneLimitExceeded,
    #[error("map PDF output exceeds {limit} bytes")]
    OutputLimitExceeded { limit: usize },
    #[error("map PDF allocation failed")]
    Allocation,
    #[error("map PDF size arithmetic overflowed")]
    SizeOverflow,
    #[error(transparent)]
    Layout(#[from] LayoutError),
    #[error(transparent)]
    Identity(#[from] crate::maps::svg::RenderError),
    #[error(transparent)]
    Encoder(#[from] EncoderError),
}

map_failure!(std::fmt::Error => PdfError::Allocation);

map_failure!(std::collections::TryReserveError => PdfError::Allocation);

pub fn render_pdf(graph: &CanonicalGraph<'_>, limits: PdfLimits) -> Result<Vec<u8>, PdfError> {
    if graph.nodes().is_empty() && graph.edges().is_empty() && graph.evidence().is_empty() {
        let label = if graph.coverage() == super::graph::SnapshotCoverage::Complete {
            "EMPTY INVENTORY MAP (COMPLETE SNAPSHOT)"
        } else {
            "NO RESOURCE OBSERVATIONS (PARTIAL SNAPSHOT; DEPLOYMENT UNKNOWN)"
        };
        let mut empty = String::new();
        empty.try_reserve_exact(label.len())?;
        empty.push_str(label);
        let line = StyledPdfLine::regular(empty).positioned(map_text_position(0)?);
        return encode_map_page(&[line], limits);
    }
    let layout = layout_graph(graph)?;
    let line_count = layout
        .positions()
        .len()
        .checked_add(graph.edges().len())
        .and_then(|count| count.checked_add(graph.evidence().len()))
        .ok_or(PdfError::SizeOverflow)?
        .max(1);
    if !decision::page_admitted(line_count, limits.max_lines.min(MAX_MAP_PAGE_LINES)) {
        return Err(PdfError::PageLimitExceeded {
            actual: line_count,
            limit: limits.max_lines.min(MAX_MAP_PAGE_LINES),
        });
    }
    if !decision::scene_counts_admitted(
        layout.positions().len(),
        graph.edges().len(),
        graph.evidence().len(),
    ) {
        return Err(PdfError::SceneLimitExceeded);
    }

    let mut lines: Vec<StyledPdfLine> = crate::try_vec_exact(line_count, PdfError::Allocation)?;
    for position in layout.positions() {
        let key = position.node();
        let id = node_identity_id(key)?;
        let capacity = id
            .len()
            .checked_add(key.account.as_str().len())
            .and_then(|n| n.checked_add(key.region.as_str().len()))
            .and_then(|n| n.checked_add(key.kind.as_str().len()))
            .and_then(|n| n.checked_add(key.id.as_str().len()))
            .and_then(|n| n.checked_add(40))
            .ok_or(PdfError::SizeOverflow)?;
        let mut line = String::new();
        line.try_reserve_exact(capacity)?;
        write!(
            &mut line,
            "NODE {id} {} / {} / {} / {} at {},{}",
            key.account,
            key.region.as_str(),
            key.kind,
            key.id,
            position.x(),
            position.y()
        )?;
        let grid_column = position.x().checked_rem(8).ok_or(PdfError::SizeOverflow)?;
        let grid_row = position
            .x()
            .checked_div(8)
            .and_then(|row| position.y().checked_mul(8)?.checked_add(row))
            .ok_or(PdfError::SizeOverflow)?;
        let x = grid_column
            .checked_mul(100)
            .and_then(|value| value.checked_add(24))
            .ok_or(PdfError::SizeOverflow)?;
        let y = grid_row
            .checked_mul(20)
            .and_then(|value| 560usize.checked_sub(value))
            .ok_or(PdfError::SizeOverflow)?;
        let vector = PdfVector::Node {
            x,
            y,
            width: 80,
            height: 16,
        };
        push_map_line(
            &mut lines,
            line,
            false,
            Some(vector),
            limits.max_lines.min(MAX_MAP_PAGE_LINES),
        )?;
    }
    for (edge_index, edge) in graph.edges().iter().enumerate() {
        let status = match edge.resolution() {
            crate::snapshot::s05::ResolutionStatus::VerifiedResolved => "verified-resolved",
            crate::snapshot::s05::ResolutionStatus::VerifiedAmbiguous => "verified-ambiguous",
            crate::snapshot::s05::ResolutionStatus::Unresolved => "unresolved",
            crate::snapshot::s05::ResolutionStatus::UnverifiedClaim => "unverified-claim",
        };
        let capacity = edge
            .relation()
            .len()
            .checked_add(status.len())
            .and_then(|n| n.checked_add(48))
            .ok_or(PdfError::SizeOverflow)?;
        let mut line = String::new();
        line.try_reserve_exact(capacity)?;
        write!(&mut line, "EDGE {edge_index} {status} {}", edge.relation())?;
        let vector = layout.routes().get(edge_index).and_then(|route| {
            let source = layout.positions().get(route.source_index())?;
            let point = |position: &super::layout::Position<'_>| {
                let column = position.x().checked_rem(8)?;
                let row = position
                    .x()
                    .checked_div(8)?
                    .checked_add(position.y().checked_mul(8)?)?;
                let x = column.checked_mul(100)?.checked_add(64)?;
                let y = row
                    .checked_mul(20)
                    .and_then(|value| 568usize.checked_sub(value))?;
                Some((x, y))
            };
            let (x1, y1) = point(source)?;
            match route.target_index() {
                Some(target_index) => {
                    let target = layout.positions().get(target_index)?;
                    let (x2, y2) = point(target)?;
                    Some(PdfVector::Edge { x1, y1, x2, y2 })
                }
                None => x1
                    .checked_add(18)
                    .map(|x2| PdfVector::Edge { x1, y1, x2, y2: y1 }),
            }
        });
        let resolved_vector = vector.ok_or(PdfError::SceneLimitExceeded)?;
        push_map_line(
            &mut lines,
            line,
            false,
            Some(resolved_vector),
            limits.max_lines.min(MAX_MAP_PAGE_LINES),
        )?;
    }
    for (evidence_index, finding) in graph.evidence().iter().enumerate() {
        let id = finding.stable_id();
        let capacity = id
            .as_bytes()
            .len()
            .checked_mul(2)
            .and_then(|n| n.checked_add(96))
            .ok_or(PdfError::SizeOverflow)?;
        let mut line = String::new();
        line.try_reserve_exact(capacity)?;
        write!(
            &mut line,
            "EVIDENCE {evidence_index} period={} stable-id=",
            finding.period()
        )?;
        for byte in id.as_bytes() {
            write!(&mut line, "{byte:02x}")?;
        }
        push_map_line(
            &mut lines,
            line,
            true,
            None,
            limits.max_lines.min(MAX_MAP_PAGE_LINES),
        )?;
    }
    encode_map_page(&lines, limits)
}

fn encode_map_page(lines: &[StyledPdfLine], limits: PdfLimits) -> Result<Vec<u8>, PdfError> {
    let pages: [&[StyledPdfLine]; 1] = [lines];
    match encode_document_with_page_size(&pages, limits.max_bytes, (842, 595)) {
        Ok(bytes) if decision::output_admitted(bytes.len(), limits.max_bytes) => Ok(bytes),
        Ok(_) | Err(EncoderError::TooManyBytes) => Err(PdfError::OutputLimitExceeded {
            limit: limits.max_bytes,
        }),
        Err(EncoderError::Allocation) => Err(PdfError::Allocation),
        Err(error) => Err(PdfError::Encoder(error)),
    }
}

fn push_map_line(
    lines: &mut Vec<StyledPdfLine>,
    text: String,
    evidence: bool,
    vector: Option<PdfVector>,
    line_limit: usize,
) -> Result<(), PdfError> {
    let normalized = if text
        .bytes()
        .all(|byte| byte == b' ' || (byte.is_ascii_graphic() && byte != b'\\'))
    {
        text
    } else {
        pdf_text_bounded(&text, "map line", text.len())?
    };
    let mut remaining = normalized.as_str();
    let mut first = true;
    for _ in 0..normalized.len() {
        if remaining.is_empty() {
            break;
        }
        if lines.len() >= line_limit {
            return Err(PdfError::PageLimitExceeded {
                actual: lines.len().checked_add(1).ok_or(PdfError::SizeOverflow)?,
                limit: line_limit,
            });
        }
        let (chunk, rest) =
            split_normalized(remaining, MAX_MAP_TEXT_CHARS, |token| Some(token.len()))?;
        if chunk.is_empty() || rest.len() >= remaining.len() {
            return Err(EncoderError::InvalidDocument.into());
        }
        push_map_chunk(lines, chunk, evidence, vector, first)?;
        remaining = rest;
        first = false;
    }
    Ok(())
}

fn push_map_chunk(
    lines: &mut Vec<StyledPdfLine>,
    chunk: &str,
    evidence: bool,
    vector: Option<PdfVector>,
    first: bool,
) -> Result<(), PdfError> {
    let mut part = String::new();
    part.try_reserve_exact(chunk.len())?;
    part.push_str(chunk);
    let position = map_text_position(lines.len())?;
    let styled = if evidence {
        StyledPdfLine::evidence(part)
    } else {
        StyledPdfLine::regular(part)
    }
    .positioned(position);
    lines.try_reserve(1)?;
    lines.push(if first {
        if let Some(present_vector) = vector {
            styled.with_vector(&present_vector)
        } else {
            styled
        }
    } else {
        styled
    });
    Ok(())
}

fn map_text_position(line_index: usize) -> Result<(usize, usize), PdfError> {
    let y_offset = line_index.checked_mul(12).ok_or(PdfError::SizeOverflow)?;
    let y = 580usize
        .checked_sub(y_offset)
        .filter(|baseline| *baseline >= 16)
        .ok_or(PdfError::SceneLimitExceeded)?;
    Ok((50, y))
}

#[derive(Debug, Default)]
pub struct PdfPublication {
    bytes: Option<Vec<u8>>,
}

impl PdfPublication {
    pub fn replace(
        &mut self,
        graph: &CanonicalGraph<'_>,
        limits: PdfLimits,
    ) -> Result<(), PdfError> {
        self.bytes = None;
        self.bytes = Some(render_pdf(graph, limits)?);
        Ok(())
    }

    #[must_use]
    pub fn bytes(&self) -> Option<&[u8]> {
        self.bytes.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
fn extract_text_lopdf(bytes: &[u8]) -> Result<String, Box<dyn std::error::Error>> {
    let doc = lopdf::Document::load_mem(bytes)?;
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    Ok(doc.extract_text(&pages)?)
}
    use crate::maps::graph::{SnapshotCoverage, SnapshotEvidence};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    fn empty_graph() -> CanonicalGraph<'static> {
        CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &[],
            edges: &[],
            evidence: &[],
        })
        .unwrap()
    }

    #[test]
    fn map_text_uses_the_report_unicode_escape_convention() -> Result<(), PdfError> {
        use crate::report::pdf::encode::PdfLine;

        let mut lines = Vec::new();
        push_map_line(&mut lines, "café".to_owned(), false, None, 48)?;
        assert_eq!(lines.first().map(PdfLine::text), Some(r"caf\u{E9}"));
        Ok(())
    }

    #[test]
    fn map_wrap_keeps_display_escapes_whole_and_counts_continuations() -> Result<(), PdfError> {
        use crate::report::pdf::encode::PdfLine;

        let first = "x".repeat(MAX_MAP_TEXT_CHARS - 1);
        for (raw, token) in [
            ("\\", r"\\"),
            ("\r", r"\u{000D}"),
            ("é", r"\u{E9}"),
            ("Ж", r"\u{416}"),
            ("東", r"\u{6771}"),
            ("\u{10000}", r"\u{10000}"),
            ("\u{10ffff}", r"\u{10FFFF}"),
        ] {
            let mut lines = Vec::new();
            push_map_line(&mut lines, format!("{first}{raw}end"), false, None, 2)?;
            assert_eq!(lines.first().map(PdfLine::text), Some(first.as_str()));
            assert_eq!(
                lines.last().map(PdfLine::text),
                Some(format!("{token}end").as_str())
            );
            assert!(
                lines
                    .iter()
                    .all(|line| line.text().len() <= MAX_MAP_TEXT_CHARS)
            );
        }
        let mut lines = Vec::new();
        let text = format!("{first}é{}", "x".repeat(67));
        assert!(matches!(
            push_map_line(&mut lines, text, false, None, 2),
            Err(PdfError::PageLimitExceeded {
                actual: 3,
                limit: 2
            })
        ));
        Ok(())
    }

    #[test]
    fn map_extraction_distinguishes_unicode_and_literal_escapes()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut lines = Vec::new();
        push_map_line(&mut lines, "é\\u{E9}\t\\u{0009}".to_owned(), false, None, 1)?;
        let bytes =
            encode_document_with_page_size(&[lines.as_slice()], MAX_MAP_PDF_BYTES, (842, 595))?;
        let text = extract_text_lopdf(&bytes)?;
        assert!(text.contains(r"\u{E9}\\u{E9}\u{0009}\\u{0009}"));
        Ok(())
    }

    #[test]
    fn empty_partial_map_does_not_claim_an_empty_inventory() {
        let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Partial,
            nodes: &[],
            edges: &[],
            evidence: &[],
        })
        .unwrap();
        let bytes = render_pdf(&graph, PdfLimits::maximum()).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("NO RESOURCE OBSERVATIONS"));
        assert!(text.contains("PARTIAL SNAPSHOT"));
        assert!(text.contains("DEPLOYMENT UNKNOWN"));
        assert!(!text.contains("EMPTY INVENTORY MAP"));
    }

    #[test]
    fn public_pdf_is_one_page_and_failed_replace_clears_publication() {
        assert!(PdfLimits::new(1024, 1).is_ok());
        assert!(matches!(
            PdfLimits::new(1023, 1),
            Err(PdfError::InvalidLimits)
        ));
        assert!(matches!(
            PdfLimits::new(1024, 49),
            Err(PdfError::InvalidLimits)
        ));
        assert!(decision::page_admitted(48, 48));
        assert!(!decision::page_admitted(49, 48));
        assert!(decision::output_admitted(1024, 1024));
        assert!(!decision::output_admitted(1025, 1024));

        let graph = empty_graph();
        let mut publication = PdfPublication::default();
        publication.replace(&graph, PdfLimits::maximum()).unwrap();
        let bytes = publication.bytes().unwrap();
        assert!(bytes.starts_with(b"%PDF-1.4\n"));
        assert!(String::from_utf8_lossy(bytes).contains("EMPTY INVENTORY MAP"));

        let nodes = [
            ResourceKey {
                account: AccountId::parse("123456789012").unwrap(),
                region: Region::parse("us-east-1").unwrap(),
                kind: Kind::parse("aws::ec2::Instance").unwrap(),
                id: ResourceId::parse("i-12345678").unwrap(),
            },
            ResourceKey {
                account: AccountId::parse("123456789012").unwrap(),
                region: Region::parse("us-east-1").unwrap(),
                kind: Kind::parse("aws::ec2::Instance").unwrap(),
                id: ResourceId::parse(&"x".repeat(1024)).unwrap(),
            },
        ];
        let oversized = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &[],
            evidence: &[],
        })
        .unwrap();
        assert!(matches!(
            publication.replace(&oversized, PdfLimits::new(1024, 1).unwrap()),
            Err(PdfError::PageLimitExceeded {
                actual: 2,
                limit: 1
            })
        ));
        assert!(publication.bytes().is_none());
        publication
            .replace(&oversized, PdfLimits::maximum())
            .unwrap();
        assert!(
            publication
                .bytes()
                .is_some_and(|item_bytes| item_bytes.len() > 1024)
        );
        assert!(matches!(
            publication.replace(&oversized, PdfLimits::new(1024, 48).unwrap()),
            Err(PdfError::OutputLimitExceeded { limit: 1024 })
        ));
        assert!(publication.bytes().is_none());
        publication.replace(&graph, PdfLimits::maximum()).unwrap();
        assert!(publication.bytes().is_some());
    }
}
