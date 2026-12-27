use super::support::{Review, arn, inventory_rows, next};

service_policy! {
    "device-farm", inventory_rows! {
        "ListDeviceInstances" => listed("deviceInstances", arn(), next(),
            &["arn", "status", "udid"]),
        "ListInstanceProfiles" => listed("instanceProfiles", arn(), next(), &["arn", "name"]),
        "ListTestGridProjects" => listed("testGridProjects", arn(), next(), &["arn", "name"]),
        "ListVPCEConfigurations" => listed("vpceConfigurations", arn(), next(),
            &["arn", "vpceConfigurationName", "vpceServiceName", "serviceDnsName"]),
    }?;
    defer {
        GetAccountSettings => Review::Summary("Returns the number of unmetered iOS or unmetered Android devices that have been purchased by the account."),
        GetOfferingStatus => Review::Summary("Gets the current status and future status of all offerings purchased by an AWS account."),
        ListDevices => Review::Custom("Returns the public Device Farm device catalog, which is managed reference data rather than account-owned inventory.", "Gets information about unique device types."),
        ListOfferingPromotions => Review::Summary("Returns a list of offering promotions."),
        ListOfferingTransactions => Review::Custom("Returns purchase and renewal history, which is billing history rather than owned-resource inventory.", "Returns a list of all historical purchases, renewals, and system renewal transactions for an AWS account."),
        ListOfferings => Review::Custom("Returns Device Farm offerings, a managed product catalog rather than account-owned inventory.", "Returns a list of products or offerings that the user can manage through the API."),
    }
    deny {
        ListProjects => Secret,
        GetProject => Secret,
        ListArtifacts => Content,
        ListUploads => Content,
        GetUpload => Content,
        GetTestGridSession => Content,
        ListTestGridSessions => Content,
        CreateTestGridUrl => Secret,
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    CreateDevicePool, CreateInstanceProfile, CreateNetworkProfile, CreateProject,
    CreateRemoteAccessSession, CreateTestGridProject, CreateUpload, CreateVPCEConfiguration,
    DeleteDevicePool, DeleteInstanceProfile, DeleteNetworkProfile, DeleteProject,
    DeleteRemoteAccessSession, DeleteRun, DeleteTestGridProject, DeleteUpload,
    DeleteVPCEConfiguration, GetDevice, GetDeviceInstance, GetDevicePool,
    GetDevicePoolCompatibility, GetInstanceProfile, GetJob, GetNetworkProfile,
    GetRemoteAccessSession, GetRun, GetSuite, GetTest, GetTestGridProject, GetVPCEConfiguration,
    InstallToRemoteAccessSession, ListDevicePools, ListJobs, ListNetworkProfiles,
    ListRemoteAccessSessions, ListRuns, ListSamples, ListSuites, ListTagsForResource,
    ListTestGridSessionActions, ListTestGridSessionArtifacts, ListTests, ListUniqueProblems,
    PurchaseOffering, RenewOffering, ScheduleRun, StopJob, StopRemoteAccessSession, StopRun,
    TagResource, UntagResource, UpdateDeviceInstance, UpdateDevicePool, UpdateInstanceProfile,
    UpdateNetworkProfile, UpdateProject, UpdateTestGridProject, UpdateUpload,
    UpdateVPCEConfiguration,
}
