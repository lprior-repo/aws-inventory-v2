use crate::classes::DenyReason;

define_overlay! { "neptunedata";
    deny(DenyReason::Mutating) => [
        CancelGremlinQuery, CancelIndexRebuild, CancelLoaderJob, CancelMLDataProcessingJob,
        CancelMLModelTrainingJob, CancelMLModelTransformJob, CancelOpenCypherQuery,
        CreateMLEndpoint, DeleteMLEndpoint, DeletePropertygraphStatistics, DeleteSparqlStatistics,
        ExecuteFastReset, ExecuteGremlinExplainQuery, ExecuteGremlinProfileQuery,
        ExecuteGremlinQuery, ExecuteOpenCypherExplainQuery, ExecuteOpenCypherQuery,
        ManagePropertygraphStatistics, ManageSparqlStatistics, StartIndexRebuild, StartLoaderJob,
        StartMLDataProcessingJob, StartMLModelTrainingJob, StartMLModelTransformJob,
    ],
    defer("Database data plane requires a discovered per-cluster endpoint and query/job context; regional control-plane endpoints cannot execute these operations safely.") => [
        GetEngineStatus, GetGremlinQueryStatus, GetIndexRebuildStatus, GetLoaderJobStatus,
        GetMLDataProcessingJob, GetMLEndpoint, GetMLModelTrainingJob, GetMLModelTransformJob,
        GetOpenCypherQueryStatus, GetPropertygraphStatistics, GetPropertygraphSummary,
        GetRDFGraphSummary, GetSparqlStatistics, GetStorageInfo, ListGremlinQueries,
        ListIndexRebuilds, ListLoaderJobs, ListMLDataProcessingJobs, ListMLEndpoints,
        ListMLModelTrainingJobs, ListMLModelTransformJobs, ListOpenCypherQueries,
    ],
    deny(DenyReason::Content) => [GetPropertygraphStream, GetSparqlStream],
}
