use super::{
    AttachmentIssue, ComputeLinkPresentation, ComputeLinkResolution, ComputePresentation,
    ComputeRelation,
};
use std::fmt;

const MAX_REPORT_BYTES: usize = 8_388_608;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ComputeReportError {
    #[error("compute report exceeds its output bound")]
    OutputLimit,
    #[error("compute report allocation failed")]
    Allocation,
    #[error("compute report encoding failed")]
    Encoding,
}

struct ReportBuffer {
    bytes: Vec<u8>,
    failure: Option<ComputeReportError>,
}

impl ReportBuffer {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            failure: None,
        }
    }

    fn write_fmt(&mut self, arguments: fmt::Arguments<'_>) -> Result<(), ComputeReportError> {
        match fmt::write(self, arguments) {
            Ok(()) => Ok(()),
            Err(_) => Err(match self.failure.take() {
                Some(error) => error,
                None => ComputeReportError::Encoding,
            }),
        }
    }

    fn into_string(self) -> Result<String, ComputeReportError> {
        String::from_utf8(self.bytes).map_err(|_| ComputeReportError::Encoding)
    }
}

impl fmt::Write for ReportBuffer {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let Some(length) = self.bytes.len().checked_add(text.len()) else {
            self.failure = Some(ComputeReportError::OutputLimit);
            return Err(fmt::Error);
        };
        if length > MAX_REPORT_BYTES {
            self.failure = Some(ComputeReportError::OutputLimit);
            return Err(fmt::Error);
        }
        if self.bytes.try_reserve(text.len()).is_err() {
            self.failure = Some(ComputeReportError::Allocation);
            return Err(fmt::Error);
        }
        self.bytes.extend_from_slice(text.as_bytes());
        Ok(())
    }
}

impl ComputePresentation<'_> {
    pub fn render_report(&self) -> Result<String, ComputeReportError> {
        let mut output = ReportBuffer::new();
        output.write_fmt(format_args!(
            "compute-report-v1\ncoverage\t{:?}\nattachment-coverage\t{:?}\nresource-count\t{}\n",
            self.coverage,
            self.attachment_coverage,
            self.resources.len()
        ))?;
        for resource in &self.resources {
            output.write_fmt(format_args!(
                "resource\t{:?}\t{:?}\t{:?}\t{:?}\n",
                resource.account.as_str(),
                resource.region.as_str(),
                resource.kind.as_str(),
                resource.id.as_str()
            ))?;
        }
        output.write_fmt(format_args!("link-count\t{}\n", self.links.len()))?;
        for link in &self.links {
            render_link(&mut output, link)?;
        }
        output.into_string()
    }
}

fn render_link(
    output: &mut ReportBuffer,
    link: &ComputeLinkPresentation<'_>,
) -> Result<(), ComputeReportError> {
    let source = link.source();
    let target = link.target();
    output.write_fmt(format_args!(
        "link\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{}\t{}\tevidence=[",
        relation_name(link.relation()),
        source.account(),
        source.region(),
        source.kind(),
        source.id(),
        target.account(),
        target.region(),
        target.kind(),
        target.value(),
        resolution_name(link.resolution()),
        link.provenance().as_str(),
        link.typed_edge().is_some()
    ))?;
    render_evidence(output, link.evidence_keys())?;
    output.write_fmt(format_args!("]\tcandidates=["))?;
    render_candidates(output, link)?;
    output.write_fmt(format_args!("]\n"))
}

fn render_evidence(output: &mut ReportBuffer, keys: &[&str]) -> Result<(), ComputeReportError> {
    for (index, key) in keys.iter().enumerate() {
        if index > 0 {
            output.write_fmt(format_args!(","))?;
        }
        output.write_fmt(format_args!("{:?}", key))?;
    }
    Ok(())
}

fn render_candidates(
    output: &mut ReportBuffer,
    link: &ComputeLinkPresentation<'_>,
) -> Result<(), ComputeReportError> {
    let ComputeLinkResolution::Ambiguous(candidates) = link.resolution() else {
        return Ok(());
    };
    for (index, candidate) in candidates.iter().enumerate() {
        write_candidate(output, index, candidate)?;
    }
    Ok(())
}

fn write_candidate(
    output: &mut ReportBuffer,
    index: usize,
    candidate: &crate::snapshot::s05::Endpoint<'_>,
) -> Result<(), ComputeReportError> {
    if index > 0 {
        output.write_fmt(format_args!(","))?;
    }
    output.write_fmt(format_args!(
        "({:?},{:?},{:?},{:?})",
        candidate.account(),
        candidate.region(),
        candidate.kind(),
        candidate.id()
    ))?;
    Ok(())
}

fn relation_name(relation: ComputeRelation) -> &'static str {
    match relation {
        ComputeRelation::Attachment => "attached-to",
        ComputeRelation::Dependency => "depends-on",
    }
}

fn resolution_name(resolution: &ComputeLinkResolution<'_>) -> &'static str {
    match resolution {
        ComputeLinkResolution::Verified(_) => "verified",
        ComputeLinkResolution::Unverified => "unverified",
        ComputeLinkResolution::Unresolved => "unresolved",
        ComputeLinkResolution::Ambiguous(_) => "ambiguous",
        ComputeLinkResolution::UnconfiguredRelation => "unconfigured-relation",
        ComputeLinkResolution::InvalidAttachment(AttachmentIssue::EndpointKinds) => {
            "invalid-attachment:endpoint-kinds"
        }
        ComputeLinkResolution::InvalidAttachment(AttachmentIssue::CrossScope) => {
            "invalid-attachment:cross-scope"
        }
    }
}
