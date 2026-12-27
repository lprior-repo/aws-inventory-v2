use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AssociateTrackerConsumer, BatchDeleteDevicePositionHistory, BatchDeleteGeofence,
        BatchEvaluateGeofences, BatchGetDevicePosition, BatchPutGeofence, BatchUpdateDevicePosition,
        CancelJob, CreateGeofenceCollection, CreateKey, CreateMap, CreatePlaceIndex,
        CreateRouteCalculator, CreateTracker, DeleteGeofenceCollection, DeleteKey, DeleteMap,
        DeletePlaceIndex, DeleteRouteCalculator, DeleteTracker, DisassociateTrackerConsumer,
        PutGeofence, StartJob, TagResource, UntagResource, UpdateGeofenceCollection, UpdateKey,
        UpdateMap, UpdatePlaceIndex, UpdateRouteCalculator, UpdateTracker,
    ],
    deny(DenyReason::Paid) => [
        CalculateRoute, CalculateRouteMatrix, ForecastGeofenceEvents, GetPlace,
        SearchPlaceIndexForPosition, SearchPlaceIndexForSuggestions, SearchPlaceIndexForText,
    ],
    context("CollectionName") => [DescribeGeofenceCollection],
    deny(DenyReason::Secret) => [DescribeKey],
    context("MapName") => [DescribeMap],
    context("IndexName") => [DescribePlaceIndex],
    context("CalculatorName") => [DescribeRouteCalculator],
    context("TrackerName") => [DescribeTracker, ListTrackerConsumers],
    deny(DenyReason::Content) => [
        GetDevicePosition, GetDevicePositionHistory, GetGeofence, GetMapGlyphs, GetMapSprites,
        GetMapStyleDescriptor, GetMapTile, ListDevicePositions, ListGeofences,
    ],
    context("JobId") => [GetJob],
    summary => [ListJobs, ListKeys],
    context("ResourceArn") => [ListTagsForResource],
    context("TrackerName, DeviceState") => [VerifyDevicePosition],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListGeofenceCollections", "Entries", Id::Key(&["CollectionName"]), Next,
        &["CollectionName"]),
    inventory!(Region "ListMaps", "Entries", Id::Key(&["MapName"]), Next, &["MapName"]),
    inventory!(Region "ListPlaceIndexes", "Entries", Id::Key(&["IndexName"]), Next,
        &["IndexName"]),
    inventory!(Region "ListRouteCalculators", "Entries", Id::Key(&["CalculatorName"]), Next,
        &["CalculatorName"]),
    inventory!(Region "ListTrackers", "Entries", Id::Key(&["TrackerName"]), Next,
        &["TrackerName"]),
];

define_overlay!("location", GROUPS, RESOURCES);
