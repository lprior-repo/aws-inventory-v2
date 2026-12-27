use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CancelGremlinQuery,
            CancelIndexRebuild,
            CancelLoaderJob,
            CancelMLDataProcessingJob,
            CancelMLModelTrainingJob,
            CancelMLModelTransformJob,
            CancelOpenCypherQuery,
            CreateMLEndpoint,
            DeleteMLEndpoint,
            DeletePropertygraphStatistics,
            DeleteSparqlStatistics,
            ExecuteFastReset,
            ExecuteGremlinExplainQuery,
            ExecuteGremlinProfileQuery,
            ExecuteGremlinQuery,
            ExecuteOpenCypherExplainQuery,
            ExecuteOpenCypherQuery,
            ManagePropertygraphStatistics,
            ManageSparqlStatistics,
            StartIndexRebuild,
            StartLoaderJob,
            StartMLDataProcessingJob,
            StartMLModelTrainingJob,
            StartMLModelTransformJob
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        ops![
            GetEngineStatus,
            GetGremlinQueryStatus,
            GetIndexRebuildStatus,
            GetLoaderJobStatus,
            GetMLDataProcessingJob,
            GetMLEndpoint,
            GetMLModelTrainingJob,
            GetMLModelTransformJob,
            GetOpenCypherQueryStatus,
            GetPropertygraphStatistics,
            GetPropertygraphSummary,
            GetRDFGraphSummary,
            GetSparqlStatistics,
            GetStorageInfo,
            ListGremlinQueries,
            ListIndexRebuilds,
            ListLoaderJobs,
            ListMLDataProcessingJobs,
            ListMLEndpoints,
            ListMLModelTrainingJobs,
            ListMLModelTransformJobs,
            ListOpenCypherQueries
        ],
        "Database data plane requires a discovered per-cluster endpoint and query/job context; regional control-plane endpoints cannot execute these operations safely.",
    ),
    Group::deny(
        ops![GetPropertygraphStream, GetSparqlStream],
        DenyReason::Content,
    ),
];

define_overlay!("neptunedata", GROUPS, &[]);
