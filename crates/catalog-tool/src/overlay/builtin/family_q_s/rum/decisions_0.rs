service_decisions! {
    defer {
        GetAppMonitor => "Required selectors Name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AppMonitor. Pinned purpose: Retrieves the complete configuration information for one app monitor.",
    }
    deny {
        Mutating => [
            BatchCreateRumMetricDefinitions, BatchDeleteRumMetricDefinitions, CreateAppMonitor,
            DeleteAppMonitor, DeleteResourcePolicy, DeleteRumMetricsDestination, PutResourcePolicy,
            PutRumEvents, PutRumMetricsDestination, TagResource, UntagResource, UpdateAppMonitor,
            UpdateRumMetricDefinition,
        ],
    }
}
