use super::PathReport;
use crate::maps::graph::SnapshotCoverage;
use crate::maps::path::{Path, PathBound, PathSearch, UnresolvedReason};
use crate::snapshot::s05::{ReferenceOutcome, Resolution, ResolutionStatus};
use inventory_core::inventory::ResourceKey;
use std::fmt::{self, Write};

pub const MAX_PATH_REPORT_BYTES: usize = 1_048_576;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PathReportRenderError {
    #[error("rendered path report exceeds {limit} bytes")]
    OutputLimit { limit: usize },
    #[error("path report allocation failed")]
    Allocation,
    #[error("path report contains inconsistent path evidence")]
    InconsistentPath,
}

struct BoundedText {
    text: String,
    failure: Option<PathReportRenderError>,
}

impl BoundedText {
    fn new() -> Self {
        Self {
            text: String::new(),
            failure: None,
        }
    }

    fn append_fmt(&mut self, args: fmt::Arguments<'_>) -> Result<(), PathReportRenderError> {
        if self.write_fmt(args).is_err() {
            return Err(self.failure.unwrap_or(PathReportRenderError::Allocation));
        }
        Ok(())
    }

    fn finish(self) -> String {
        self.text
    }
}

impl Write for BoundedText {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        let Some(next_len) = self.text.len().checked_add(value.len()) else {
            self.failure = Some(PathReportRenderError::OutputLimit {
                limit: MAX_PATH_REPORT_BYTES,
            });
            return Err(fmt::Error);
        };
        if next_len > MAX_PATH_REPORT_BYTES {
            self.failure = Some(PathReportRenderError::OutputLimit {
                limit: MAX_PATH_REPORT_BYTES,
            });
            return Err(fmt::Error);
        }
        if self.text.try_reserve(value.len()).is_err() {
            self.failure = Some(PathReportRenderError::Allocation);
            return Err(fmt::Error);
        }
        self.text.push_str(value);
        Ok(())
    }
}

pub(super) fn render_report(report: &PathReport<'_>) -> Result<String, PathReportRenderError> {
    let mut output = BoundedText::new();
    output.append_fmt(format_args!(
        "coverage={}\n",
        coverage_name(report.coverage())
    ))?;
    match report.result() {
        PathSearch::Paths { paths, .. } => {
            output.append_fmt(format_args!(
                "result=paths\ncomplete={}\n",
                report.is_complete()
            ))?;
            write_paths(&mut output, paths)?;
        }
        PathSearch::NoKnownPath { .. } => {
            output.append_fmt(format_args!(
                "result=no-known-path\ncomplete={}\n",
                report.is_complete()
            ))?;
        }
        PathSearch::Unknown { .. } => {
            output.append_fmt(format_args!("result=unknown\ncomplete=false\n"))?;
        }
        PathSearch::Truncated { bound, paths, .. } => {
            output.append_fmt(format_args!(
                "result=truncated\nbound={}\ncomplete=false\n",
                bound_name(*bound)
            ))?;
            write_paths(&mut output, paths)?;
        }
    }
    write_unresolved(&mut output, report.unresolved())?;
    Ok(output.finish())
}

fn write_paths(output: &mut BoundedText, paths: &[Path<'_>]) -> Result<(), PathReportRenderError> {
    output.append_fmt(format_args!("paths={}\n", paths.len()))?;
    for (path_index, path) in paths.iter().enumerate() {
        output.append_fmt(format_args!("path[{path_index}]\n"))?;
        for (node_index, node) in path.nodes().iter().enumerate() {
            output.append_fmt(format_args!("node[{node_index}]="))?;
            write_resource(output, node)?;
            output.append_fmt(format_args!("\n"))?;
        }
        for (edge_index, edge) in path.edges().iter().enumerate() {
            let source = path
                .nodes()
                .get(edge_index)
                .ok_or(PathReportRenderError::InconsistentPath)?;
            let target_index = edge_index
                .checked_add(1)
                .ok_or(PathReportRenderError::InconsistentPath)?;
            let target = path
                .nodes()
                .get(target_index)
                .ok_or(PathReportRenderError::InconsistentPath)?;
            if !edge_matches(source, target, edge) {
                return Err(PathReportRenderError::InconsistentPath);
            }
            output.append_fmt(format_args!(
                "edge[{edge_index}]=relation:{:?} provenance:{} status:{} evidence=",
                edge.relation(),
                edge.provenance().as_str(),
                status_name(edge.resolution())
            ))?;
            write_evidence(output, edge)?;
            output.append_fmt(format_args!("\n"))?;
        }
    }
    Ok(())
}

fn write_unresolved(
    output: &mut BoundedText,
    unresolved: &[crate::maps::path::UnresolvedStep<'_>],
) -> Result<(), PathReportRenderError> {
    output.append_fmt(format_args!("unresolved={}\n", unresolved.len()))?;
    for (index, step) in unresolved.iter().enumerate() {
        output.append_fmt(format_args!(
            "unresolved[{index}]=reason:{} source=",
            reason_name(step.reason())
        ))?;
        write_resource(output, step.source())?;
        output.append_fmt(format_args!(" prefix="))?;
        write_prefix(output, step.known_prefix())?;
        output.append_fmt(format_args!(
            " relation:{:?} provenance:{} status:{} target=",
            step.edge().relation(),
            step.edge().provenance().as_str(),
            status_name(step.edge().resolution())
        ))?;
        write_claimed_target(output, step.edge())?;
        output.append_fmt(format_args!(" evidence="))?;
        write_evidence(output, step.edge())?;
        output.append_fmt(format_args!("\n"))?;
    }
    Ok(())
}

fn write_prefix(output: &mut BoundedText, path: &Path<'_>) -> Result<(), PathReportRenderError> {
    if path.nodes().len() != path.edges().len().saturating_add(1) {
        return Err(PathReportRenderError::InconsistentPath);
    }
    for (index, node) in path.nodes().iter().enumerate() {
        if index > 0 {
            output.append_fmt(format_args!(" -> "))?;
        }
        write_resource(output, node)?;
    }
    for (index, edge) in path.edges().iter().enumerate() {
        let source = path
            .nodes()
            .get(index)
            .ok_or(PathReportRenderError::InconsistentPath)?;
        let target_index = index
            .checked_add(1)
            .ok_or(PathReportRenderError::InconsistentPath)?;
        let target = path
            .nodes()
            .get(target_index)
            .ok_or(PathReportRenderError::InconsistentPath)?;
        if !edge_matches(source, target, edge) {
            return Err(PathReportRenderError::InconsistentPath);
        }
        output.append_fmt(format_args!(
            " [relation:{:?}, provenance:{}, evidence=",
            edge.relation(),
            edge.provenance().as_str()
        ))?;
        write_evidence(output, edge)?;
        output.append_fmt(format_args!("]"))?;
    }
    Ok(())
}

fn write_resource(
    output: &mut BoundedText,
    node: &ResourceKey,
) -> Result<(), PathReportRenderError> {
    output.append_fmt(format_args!(
        "{:?}/{:?}/{:?}/{:?}",
        node.account.as_str(),
        node.region.as_str(),
        node.kind.as_str(),
        node.id.as_str()
    ))
}

fn write_claimed_target(
    output: &mut BoundedText,
    edge: &ReferenceOutcome<'_>,
) -> Result<(), PathReportRenderError> {
    let target = edge.target();
    output.append_fmt(format_args!(
        "{:?}/{:?}/{:?}/{:?}",
        target.account(),
        target.region(),
        target.kind(),
        target.value()
    ))
}

fn write_evidence(
    output: &mut BoundedText,
    edge: &ReferenceOutcome<'_>,
) -> Result<(), PathReportRenderError> {
    output.append_fmt(format_args!("["))?;
    for (index, key) in edge.evidence_keys().iter().enumerate() {
        if index > 0 {
            output.append_fmt(format_args!(","))?;
        }
        output.append_fmt(format_args!("{key:?}"))?;
    }
    output.append_fmt(format_args!("]"))
}

fn edge_matches(source: &ResourceKey, target: &ResourceKey, edge: &ReferenceOutcome<'_>) -> bool {
    let from = edge.from();
    let from_matches = (from.account(), from.region(), from.kind(), from.id())
        == (
            source.account.as_str(),
            source.region.as_str(),
            source.kind.as_str(),
            source.id.as_str(),
        );
    let target_matches = match edge.claimed_resolution() {
        Resolution::Resolved(endpoint) => {
            (
                endpoint.account(),
                endpoint.region(),
                endpoint.kind(),
                endpoint.id(),
            ) == (
                target.account.as_str(),
                target.region.as_str(),
                target.kind.as_str(),
                target.id.as_str(),
            )
        }
        Resolution::Ambiguous(_) | Resolution::Unresolved => false,
    };
    from_matches && target_matches && edge.resolution() == ResolutionStatus::VerifiedResolved
}

fn coverage_name(coverage: SnapshotCoverage) -> &'static str {
    match coverage {
        SnapshotCoverage::Complete => "complete",
        SnapshotCoverage::Partial => "partial",
        SnapshotCoverage::Failed => "failed",
        SnapshotCoverage::Unobserved => "unobserved",
    }
}

fn status_name(status: ResolutionStatus) -> &'static str {
    match status {
        ResolutionStatus::Unresolved => "unresolved",
        ResolutionStatus::UnverifiedClaim => "unverified",
        ResolutionStatus::VerifiedResolved => "verified-resolved",
        ResolutionStatus::VerifiedAmbiguous => "verified-ambiguous",
    }
}

fn reason_name(reason: UnresolvedReason) -> &'static str {
    match reason {
        UnresolvedReason::UnresolvedClaim => "unresolved-claim",
        UnresolvedReason::AmbiguousClaim => "ambiguous-claim",
        UnresolvedReason::UnverifiedClaim => "unverified-claim",
        UnresolvedReason::MissingResolvedTarget => "missing-resolved-target",
    }
}

fn bound_name(bound: PathBound) -> &'static str {
    match bound {
        PathBound::Depth => "depth",
        PathBound::Nodes => "nodes",
        PathBound::Edges => "edges",
        PathBound::Visits => "visits",
        PathBound::Results => "results",
    }
}
