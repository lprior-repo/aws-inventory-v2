use super::policy;

reviewed_service! {
    "gameliftstreams", vec![
        regional!(ListApplications => "Items", arn("Arn"), policy::NEXT)?,
        regional!(ListStreamGroups => "Items", arn("Arn"), policy::NEXT)?,
    ];
    defer "Applications and stream-group summaries are account-owned metadata. ListStreamSessions and ListStreamSessionsByAccount return transient session/usage records, not durable inventory resources; ListStreamUrls is denied because it returns bearer stream-access URLs." => [
        GetApplication GetStreamGroup GetStreamSession GetStreamUrl ListApplicationShaderCaches
        ListStreamSessions ListStreamSessionsByAccount ListTagsForResource
    ];
    Mutating => [
        AddStreamGroupLocations AssociateApplications CreateApplication CreateStreamGroup
        CreateStreamSessionAdminShell CreateStreamSessionConnection CreateStreamUrl DeleteApplication
        DeleteStreamGroup DisassociateApplications ExportStreamSessionFiles RemoveStreamGroupLocations
        RevokeStreamUrl StartStreamSession TagResource TerminateStreamSession UntagResource
        UpdateApplication UpdateStreamGroup
    ];
    Secret => [ListStreamUrls];
}
