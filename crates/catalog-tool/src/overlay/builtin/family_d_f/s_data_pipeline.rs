use super::support::{entries, kkey, listed, trunc};

service_policy! {
    "data-pipeline", entries(&[listed(
        "ListPipelines",
        "pipelineIdList",
        kkey(&["id"]),
        trunc("marker", "marker", "hasMoreResults"),
        &["id", "name"],
    )])?;
    deny {
        GetPipelineDefinition => Content,
        EvaluateExpression => Content,
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    ActivatePipeline, AddTags, CreatePipeline, DeactivatePipeline, DeletePipeline, DescribeObjects,
    DescribePipelines, PollForTask, PutPipelineDefinition, QueryObjects, RemoveTags,
    ReportTaskProgress, ReportTaskRunnerHeartbeat, SetStatus, SetTaskStatus,
    ValidatePipelineDefinition,
}
