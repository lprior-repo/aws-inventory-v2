use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AddBridgeOutputs, AddBridgeSources, AddFlowMediaStreams, AddFlowOutputs, AddFlowSources,
        AddFlowVpcInterfaces, BatchGetDestinationEndpoint, BatchGetRouterInput,
        BatchGetRouterNetworkInterface, BatchGetRouterOutput, BatchGetSourceEndpoint,
        ConnectEndpoints, CreateBridge, CreateFlow, CreateGateway, CreateRouterInput,
        CreateRouterNetworkInterface, CreateRouterOutput, DeleteBridge, DeleteFlow, DeleteGateway,
        DeleteRouterInput, DeleteRouterNetworkInterface, DeleteRouterOutput,
        DeregisterDestinationEndpoint, DeregisterGatewayInstance, DeregisterSourceEndpoint,
        DisconnectEndpoints, GrantFlowEntitlements, PurchaseOffering, RegisterDestinationEndpoint,
        RegisterSourceEndpoint, RemoveBridgeOutput, RemoveBridgeSource, RemoveFlowMediaStream,
        RemoveFlowOutput, RemoveFlowSource, RemoveFlowVpcInterface, RestartRouterInput,
        RestartRouterOutput, RevokeFlowEntitlement, StartFlow, StartRouterInput, StartRouterOutput,
        StopFlow, StopRouterInput, StopRouterOutput, TagGlobalResource, TagResource,
        TakeRouterInput, UntagGlobalResource, UntagResource, UpdateBridge, UpdateBridgeOutput,
        UpdateBridgeSource, UpdateBridgeState, UpdateDestinationEndpoint, UpdateFlow,
        UpdateFlowEntitlement, UpdateFlowMediaStream, UpdateFlowOutput, UpdateFlowSource,
        UpdateGatewayInstance, UpdateRouterInput, UpdateRouterNetworkInterface, UpdateRouterOutput,
        UpdateSourceEndpoint,
    ],
    context("BridgeArn") => [DescribeBridge],
    context("FlowArn") => [DescribeFlow, DescribeFlowSourceMetadata, DescribeFlowSourceThumbnail],
    context("GatewayArn") => [DescribeGateway],
    context("GatewayInstanceArn") => [DescribeGatewayInstance],
    context("OfferingArn") => [DescribeOffering],
    context("ReservationArn") => [DescribeReservation],
    context("Arn") => [
        GetDestinationEndpoint, GetRouterInput, GetRouterInputSourceMetadata,
        GetRouterInputThumbnail, GetRouterNetworkInterface, GetRouterOutput, GetSourceEndpoint,
    ],
    summary => [ListEntitlements, ListOfferings, ListReservations],
    context("ResourceArn") => [ListTagsForGlobalResource, ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListBridges", "Bridges", Id::Arn("BridgeArn"), Next,
        &["BridgeArn", "BridgeState", "BridgeType", "Name", "PlacementArn"]),
    inventory!(Region "ListFlows", "Flows", Id::Arn("FlowArn"), Next,
        &["FlowArn", "Name", "SourceType", "Status"]),
    inventory!(Region "ListGateways", "Gateways", Id::Arn("GatewayArn"), Next,
        &["GatewayArn", "GatewayState", "Name"]),
    inventory!(Region "ListRouterInputs", "RouterInputs", Id::Arn("Arn"), Next,
    &[
        "Arn", "Name", "Id", "InputType", "State", "RegionName", "NetworkInterfaceArn",
        "MaintenanceScheduleType",
    ]),
    inventory!(Region "ListRouterNetworkInterfaces", "RouterNetworkInterfaces", Id::Arn("Arn"), Next,
        &["Arn", "Name", "Id", "NetworkInterfaceType", "State", "RegionName"]),
    inventory!(Region "ListRouterOutputs", "RouterOutputs", Id::Arn("Arn"), Next,
    &[
        "Arn", "Name", "Id", "OutputType", "State", "RoutedState", "RegionName",
        "RoutedInputArn", "NetworkInterfaceArn", "MaintenanceScheduleType",
    ]),
    inventory!(Region "ListGatewayInstances", "Instances", Id::Arn("GatewayInstanceArn"), Next,
        &["GatewayInstanceArn", "GatewayArn", "InstanceId", "InstanceState"]),
    inventory!(Region "ListSourceEndpoints", "SourceEndpoints", Id::Arn("Arn"), Next,
        &["Arn", "Id", "Name", "ResourceShareOwnership"]),
    inventory!(Region "ListDestinationEndpoints", "DestinationEndpoints", Id::Arn("Arn"), Next,
        &["Arn", "Id", "Name", "ResourceShareOwnership"]),
];

define_overlay!("mediaconnect", GROUPS, RESOURCES);
