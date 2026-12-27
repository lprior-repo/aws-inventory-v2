use super::support::{inventory_rows, karn, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "device-farm",
        inventory_rows! {
            "ListDeviceInstances" => listed("deviceInstances", karn("arn"), tok("nextToken"),
                &["arn", "status", "udid"]),
            "ListInstanceProfiles" => listed("instanceProfiles", karn("arn"), tok("nextToken"), &["arn", "name"]),
            "ListTestGridProjects" => listed("testGridProjects", karn("arn"), tok("nextToken"), &["arn", "name"]),
            "ListVPCEConfigurations" => listed("vpceConfigurations", karn("arn"), tok("nextToken"),
                &["arn", "vpceConfigurationName", "vpceServiceName", "serviceDnsName"]),
        }?,
        &[
            super::s_device_farm_decisions_0::ENTRIES,
            super::s_device_farm_decisions_1::ENTRIES,
        ],
        &[
            ("ListProjects", DenyReason::Secret),
            ("GetProject", DenyReason::Secret),
            ("ListArtifacts", DenyReason::Content),
            ("ListUploads", DenyReason::Content),
            ("GetUpload", DenyReason::Content),
            ("GetTestGridSession", DenyReason::Content),
            ("ListTestGridSessions", DenyReason::Content),
            ("CreateTestGridUrl", DenyReason::Secret),
        ],
        MODEL_DEFERRALS,
    )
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
