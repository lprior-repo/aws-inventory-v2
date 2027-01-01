use crate::maps::graph::{CanonicalGraph, GraphError, SnapshotEvidence};
use crate::maps::path::{PathError, PathLimits, PathSearch};
use inventory_core::inventory::ResourceKey;

#[path = "path_report/render.rs"]
mod render;
pub use render::{MAX_PATH_REPORT_BYTES, PathReportRenderError};

#[derive(Clone, Copy, Debug)]
pub struct SelectedPathEndpoints<'a> {
    source: &'a ResourceKey,
    target: &'a ResourceKey,
}

impl<'a> SelectedPathEndpoints<'a> {
    #[must_use]
    pub fn new(source: &'a ResourceKey, target: &'a ResourceKey) -> Self {
        Self { source, target }
    }
}

#[derive(Debug)]
pub struct PathReport<'a> {
    result: PathSearch<'a>,
}

#[derive(Debug, Default)]
pub struct PathReportPublication<'a> {
    report: Option<PathReport<'a>>,
    rendered: Option<String>,
}

impl<'a> PathReportPublication<'a> {
    pub fn replace(
        &mut self,
        input: &SnapshotEvidence<'a>,
        selected: SelectedPathEndpoints<'_>,
        limits: PathLimits,
    ) -> Result<(), PathReportError> {
        self.report = None;
        self.rendered = None;
        let report = PathReport::from_snapshot(input, selected, limits)?;
        let rendered = report.render_text()?;
        self.report = Some(report);
        self.rendered = Some(rendered);
        Ok(())
    }

    #[must_use]
    pub fn get(&self) -> Option<&PathReport<'a>> {
        self.report.as_ref()
    }

    #[must_use]
    pub fn rendered(&self) -> Option<&str> {
        self.rendered.as_deref()
    }
}

impl<'a> PathReport<'a> {
    #[must_use]
    pub fn paths(&self) -> &[crate::maps::path::Path<'a>] {
        self.result.paths()
    }

    #[must_use]
    pub fn unresolved(&self) -> &[crate::maps::path::UnresolvedStep<'a>] {
        self.result.unresolved()
    }

    #[must_use]
    pub fn has_known_path(&self) -> bool {
        self.result.has_known_path()
    }

    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.result.is_complete()
    }

    #[must_use]
    pub fn coverage(&self) -> crate::maps::graph::SnapshotCoverage {
        self.result.coverage()
    }

    #[must_use]
    pub fn truncation(&self) -> Option<crate::maps::path::PathBound> {
        self.result.truncation()
    }

    pub fn from_snapshot(
        input: &SnapshotEvidence<'a>,
        selected: SelectedPathEndpoints<'_>,
        limits: PathLimits,
    ) -> Result<Self, PathReportError> {
        let graph = CanonicalGraph::from_snapshot(input)?;
        let result = graph.explain_paths(selected.source, selected.target, limits)?;
        Ok(Self { result })
    }

    #[must_use]
    pub fn result(&self) -> &PathSearch<'a> {
        &self.result
    }

    pub fn render_text(&self) -> Result<String, PathReportRenderError> {
        render::render_report(self)
    }
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PathReportError {
    #[error("path graph could not be admitted: {0}")]
    Graph(#[from] GraphError),
    #[error("selected path explanation failed: {0}")]
    Path(#[from] PathError),
    #[error("path report rendering failed: {0}")]
    Render(#[from] PathReportRenderError),
}
