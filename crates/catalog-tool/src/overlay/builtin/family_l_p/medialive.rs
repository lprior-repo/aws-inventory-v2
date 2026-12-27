use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AcceptInputDeviceTransfer, BatchDelete, BatchStart, BatchStop, BatchUpdateSchedule,
        CancelInputDeviceTransfer, ClaimDevice, CreateChannel, CreateChannelPlacementGroup,
        CreateCloudWatchAlarmTemplate, CreateCloudWatchAlarmTemplateGroup, CreateCluster,
        CreateEventBridgeRuleTemplate, CreateEventBridgeRuleTemplateGroup, CreateInput,
        CreateInputSecurityGroup, CreateMultiplex, CreateMultiplexProgram, CreateNetwork,
        CreateNode, CreateNodeRegistrationScript, CreatePartnerInput, CreateSdiSource,
        CreateSignalMap, CreateTags, DeleteChannel, DeleteChannelPlacementGroup,
        DeleteCloudWatchAlarmTemplate, DeleteCloudWatchAlarmTemplateGroup, DeleteCluster,
        DeleteEventBridgeRuleTemplate, DeleteEventBridgeRuleTemplateGroup, DeleteInput,
        DeleteInputSecurityGroup, DeleteMultiplex, DeleteMultiplexProgram, DeleteNetwork,
        DeleteNode, DeleteReservation, DeleteSchedule, DeleteSdiSource, DeleteSignalMap, DeleteTags,
        PurchaseOffering, RebootInputDevice, RejectInputDeviceTransfer, RestartChannelPipelines,
        StartChannel, StartDeleteMonitorDeployment, StartInputDevice,
        StartInputDeviceMaintenanceWindow, StartMonitorDeployment, StartMultiplex,
        StartUpdateSignalMap, StopChannel, StopInputDevice, StopMultiplex, TransferInputDevice,
        UpdateAccountConfiguration, UpdateChannel, UpdateChannelClass, UpdateChannelPlacementGroup,
        UpdateCloudWatchAlarmTemplate, UpdateCloudWatchAlarmTemplateGroup, UpdateCluster,
        UpdateEventBridgeRuleTemplate, UpdateEventBridgeRuleTemplateGroup, UpdateInput,
        UpdateInputDevice, UpdateInputSecurityGroup, UpdateMultiplex, UpdateMultiplexProgram,
        UpdateNetwork, UpdateNode, UpdateNodeState, UpdateReservation, UpdateSdiSource,
    ],
    summary => [DescribeAccountConfiguration, ListOfferings, ListReservations, ListVersions],
    context("ChannelId") => [DescribeChannel, DescribeSchedule, ListAlerts],
    context("ChannelPlacementGroupId, ClusterId") => [DescribeChannelPlacementGroup],
    context("ClusterId") => [DescribeCluster, ListClusterAlerts],
    context("InputId") => [DescribeInput],
    context("InputDeviceId") => [DescribeInputDevice],
    context("InputDeviceId, Accept") => [DescribeInputDeviceThumbnail],
    context("InputSecurityGroupId") => [DescribeInputSecurityGroup],
    context("MultiplexId") => [DescribeMultiplex, ListMultiplexAlerts, ListMultiplexPrograms],
    context("MultiplexId, ProgramName") => [DescribeMultiplexProgram],
    context("NetworkId") => [DescribeNetwork],
    context("ClusterId, NodeId") => [DescribeNode],
    context("OfferingId") => [DescribeOffering],
    context("ReservationId") => [DescribeReservation],
    context("SdiSourceId") => [DescribeSdiSource],
    context("ChannelId, PipelineId, ThumbnailType") => [DescribeThumbnails],
    context("Identifier") => [
        GetCloudWatchAlarmTemplate, GetCloudWatchAlarmTemplateGroup, GetEventBridgeRuleTemplate,
        GetEventBridgeRuleTemplateGroup, GetSignalMap,
    ],
    context("TransferType") => [ListInputDeviceTransfers],
    context("ResourceArn") => [ListTagsForResource],
};

#[path = "medialive_resources.rs"]
mod resources;
use resources::RESOURCES;

define_overlay!("medialive", GROUPS, RESOURCES);
