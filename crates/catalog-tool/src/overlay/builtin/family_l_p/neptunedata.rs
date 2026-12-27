use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CancelGremlinQuery",
            "CancelIndexRebuild",
            "CancelLoaderJob",
            "CancelMLDataProcessingJob",
            "CancelMLModelTrainingJob",
            "CancelMLModelTransformJob",
            "CancelOpenCypherQuery",
            "CreateMLEndpoint",
            "DeleteMLEndpoint",
            "DeletePropertygraphStatistics",
            "DeleteSparqlStatistics",
            "ExecuteFastReset",
            "ExecuteGremlinExplainQuery",
            "ExecuteGremlinProfileQuery",
            "ExecuteGremlinQuery",
            "ExecuteOpenCypherExplainQuery",
            "ExecuteOpenCypherQuery",
            "ManagePropertygraphStatistics",
            "ManageSparqlStatistics",
            "StartIndexRebuild",
            "StartLoaderJob",
            "StartMLDataProcessingJob",
            "StartMLModelTrainingJob",
            "StartMLModelTransformJob",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "GetEngineStatus",
            "GetGremlinQueryStatus",
            "GetIndexRebuildStatus",
            "GetLoaderJobStatus",
            "GetMLDataProcessingJob",
            "GetMLEndpoint",
            "GetMLModelTrainingJob",
            "GetMLModelTransformJob",
            "GetOpenCypherQueryStatus",
            "GetPropertygraphStatistics",
            "GetPropertygraphSummary",
            "GetRDFGraphSummary",
            "GetSparqlStatistics",
            "GetStorageInfo",
            "ListGremlinQueries",
            "ListIndexRebuilds",
            "ListLoaderJobs",
            "ListMLDataProcessingJobs",
            "ListMLEndpoints",
            "ListMLModelTrainingJobs",
            "ListMLModelTransformJobs",
            "ListOpenCypherQueries",
        ],
        "Database data plane requires a discovered per-cluster endpoint and query/job context; regional control-plane endpoints cannot execute these operations safely.",
    ),
    Group::deny(
        &["GetPropertygraphStream", "GetSparqlStream"],
        DenyReason::Content,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("neptunedata", GROUPS, &[])
}
