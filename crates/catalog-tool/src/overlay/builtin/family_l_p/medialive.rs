use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AcceptInputDeviceTransfer",
            "BatchDelete",
            "BatchStart",
            "BatchStop",
            "BatchUpdateSchedule",
            "CancelInputDeviceTransfer",
            "ClaimDevice",
            "CreateChannel",
            "CreateChannelPlacementGroup",
            "CreateCloudWatchAlarmTemplate",
            "CreateCloudWatchAlarmTemplateGroup",
            "CreateCluster",
            "CreateEventBridgeRuleTemplate",
            "CreateEventBridgeRuleTemplateGroup",
            "CreateInput",
            "CreateInputSecurityGroup",
            "CreateMultiplex",
            "CreateMultiplexProgram",
            "CreateNetwork",
            "CreateNode",
            "CreateNodeRegistrationScript",
            "CreatePartnerInput",
            "CreateSdiSource",
            "CreateSignalMap",
            "CreateTags",
            "DeleteChannel",
            "DeleteChannelPlacementGroup",
            "DeleteCloudWatchAlarmTemplate",
            "DeleteCloudWatchAlarmTemplateGroup",
            "DeleteCluster",
            "DeleteEventBridgeRuleTemplate",
            "DeleteEventBridgeRuleTemplateGroup",
            "DeleteInput",
            "DeleteInputSecurityGroup",
            "DeleteMultiplex",
            "DeleteMultiplexProgram",
            "DeleteNetwork",
            "DeleteNode",
            "DeleteReservation",
            "DeleteSchedule",
            "DeleteSdiSource",
            "DeleteSignalMap",
            "DeleteTags",
            "PurchaseOffering",
            "RebootInputDevice",
            "RejectInputDeviceTransfer",
            "RestartChannelPipelines",
            "StartChannel",
            "StartDeleteMonitorDeployment",
            "StartInputDevice",
            "StartInputDeviceMaintenanceWindow",
            "StartMonitorDeployment",
            "StartMultiplex",
            "StartUpdateSignalMap",
            "StopChannel",
            "StopInputDevice",
            "StopMultiplex",
            "TransferInputDevice",
            "UpdateAccountConfiguration",
            "UpdateChannel",
            "UpdateChannelClass",
            "UpdateChannelPlacementGroup",
            "UpdateCloudWatchAlarmTemplate",
            "UpdateCloudWatchAlarmTemplateGroup",
            "UpdateCluster",
            "UpdateEventBridgeRuleTemplate",
            "UpdateEventBridgeRuleTemplateGroup",
            "UpdateInput",
            "UpdateInputDevice",
            "UpdateInputSecurityGroup",
            "UpdateMultiplex",
            "UpdateMultiplexProgram",
            "UpdateNetwork",
            "UpdateNode",
            "UpdateNodeState",
            "UpdateReservation",
            "UpdateSdiSource",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "DescribeAccountConfiguration",
            "ListOfferings",
            "ListReservations",
            "ListVersions",
        ],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["DescribeChannel", "DescribeSchedule", "ListAlerts"],
        "Expansion requires request context (ChannelId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeChannelPlacementGroup"],
        "Expansion requires request context (ChannelPlacementGroupId, ClusterId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeCluster", "ListClusterAlerts"],
        "Expansion requires request context (ClusterId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeInput"],
        "Expansion requires request context (InputId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeInputDevice"],
        "Expansion requires request context (InputDeviceId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeInputDeviceThumbnail"],
        "Expansion requires request context (InputDeviceId, Accept); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeInputSecurityGroup"],
        "Expansion requires request context (InputSecurityGroupId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "DescribeMultiplex",
            "ListMultiplexAlerts",
            "ListMultiplexPrograms",
        ],
        "Expansion requires request context (MultiplexId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeMultiplexProgram"],
        "Expansion requires request context (MultiplexId, ProgramName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeNetwork"],
        "Expansion requires request context (NetworkId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeNode"],
        "Expansion requires request context (ClusterId, NodeId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeOffering"],
        "Expansion requires request context (OfferingId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeReservation"],
        "Expansion requires request context (ReservationId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeSdiSource"],
        "Expansion requires request context (SdiSourceId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeThumbnails"],
        "Expansion requires request context (ChannelId, PipelineId, ThumbnailType); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "GetCloudWatchAlarmTemplate",
            "GetCloudWatchAlarmTemplateGroup",
            "GetEventBridgeRuleTemplate",
            "GetEventBridgeRuleTemplateGroup",
            "GetSignalMap",
        ],
        "Expansion requires request context (Identifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListInputDeviceTransfers"],
        "Expansion requires request context (TransferType); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

#[path = "medialive_resources.rs"]
mod resources;
use resources::RESOURCES;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("medialive", GROUPS, RESOURCES)
}
