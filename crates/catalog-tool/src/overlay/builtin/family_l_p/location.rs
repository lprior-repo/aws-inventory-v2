use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AssociateTrackerConsumer,
            BatchDeleteDevicePositionHistory,
            BatchDeleteGeofence,
            BatchEvaluateGeofences,
            BatchGetDevicePosition,
            BatchPutGeofence,
            BatchUpdateDevicePosition,
            CancelJob,
            CreateGeofenceCollection,
            CreateKey,
            CreateMap,
            CreatePlaceIndex,
            CreateRouteCalculator,
            CreateTracker,
            DeleteGeofenceCollection,
            DeleteKey,
            DeleteMap,
            DeletePlaceIndex,
            DeleteRouteCalculator,
            DeleteTracker,
            DisassociateTrackerConsumer,
            PutGeofence,
            StartJob,
            TagResource,
            UntagResource,
            UpdateGeofenceCollection,
            UpdateKey,
            UpdateMap,
            UpdatePlaceIndex,
            UpdateRouteCalculator,
            UpdateTracker
        ],
        DenyReason::Mutating,
    ),
    Group::deny(
        ops![
            CalculateRoute,
            CalculateRouteMatrix,
            ForecastGeofenceEvents,
            GetPlace,
            SearchPlaceIndexForPosition,
            SearchPlaceIndexForSuggestions,
            SearchPlaceIndexForText
        ],
        DenyReason::Paid,
    ),
    Group::context(ops![DescribeGeofenceCollection], "CollectionName"),
    Group::deny(ops![DescribeKey], DenyReason::Secret),
    Group::context(ops![DescribeMap], "MapName"),
    Group::context(ops![DescribePlaceIndex], "IndexName"),
    Group::context(ops![DescribeRouteCalculator], "CalculatorName"),
    Group::context(ops![DescribeTracker, ListTrackerConsumers], "TrackerName"),
    Group::deny(
        ops![
            GetDevicePosition,
            GetDevicePositionHistory,
            GetGeofence,
            GetMapGlyphs,
            GetMapSprites,
            GetMapStyleDescriptor,
            GetMapTile,
            ListDevicePositions,
            ListGeofences
        ],
        DenyReason::Content,
    ),
    Group::context(ops![GetJob], "JobId"),
    Group::summary(ops![ListJobs, ListKeys]),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
    Group::context(ops![VerifyDevicePosition], "TrackerName, DeviceState"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListGeofenceCollections",
        "Entries",
        Id::Key(&["CollectionName"]),
        Some(("NextToken", "NextToken")),
        &["CollectionName"],
        None,
    ),
    Resource::regional_inventory(
        "ListMaps",
        "Entries",
        Id::Key(&["MapName"]),
        Some(("NextToken", "NextToken")),
        &["MapName"],
        None,
    ),
    Resource::regional_inventory(
        "ListPlaceIndexes",
        "Entries",
        Id::Key(&["IndexName"]),
        Some(("NextToken", "NextToken")),
        &["IndexName"],
        None,
    ),
    Resource::regional_inventory(
        "ListRouteCalculators",
        "Entries",
        Id::Key(&["CalculatorName"]),
        Some(("NextToken", "NextToken")),
        &["CalculatorName"],
        None,
    ),
    Resource::regional_inventory(
        "ListTrackers",
        "Entries",
        Id::Key(&["TrackerName"]),
        Some(("NextToken", "NextToken")),
        &["TrackerName"],
        None,
    ),
];

define_overlay!("location", GROUPS, RESOURCES);
