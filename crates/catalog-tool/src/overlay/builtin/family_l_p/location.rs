use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AssociateTrackerConsumer",
            "BatchDeleteDevicePositionHistory",
            "BatchDeleteGeofence",
            "BatchEvaluateGeofences",
            "BatchGetDevicePosition",
            "BatchPutGeofence",
            "BatchUpdateDevicePosition",
            "CancelJob",
            "CreateGeofenceCollection",
            "CreateKey",
            "CreateMap",
            "CreatePlaceIndex",
            "CreateRouteCalculator",
            "CreateTracker",
            "DeleteGeofenceCollection",
            "DeleteKey",
            "DeleteMap",
            "DeletePlaceIndex",
            "DeleteRouteCalculator",
            "DeleteTracker",
            "DisassociateTrackerConsumer",
            "PutGeofence",
            "StartJob",
            "TagResource",
            "UntagResource",
            "UpdateGeofenceCollection",
            "UpdateKey",
            "UpdateMap",
            "UpdatePlaceIndex",
            "UpdateRouteCalculator",
            "UpdateTracker",
        ],
        DenyReason::Mutating,
    ),
    Group::deny(
        &[
            "CalculateRoute",
            "CalculateRouteMatrix",
            "ForecastGeofenceEvents",
            "GetPlace",
            "SearchPlaceIndexForPosition",
            "SearchPlaceIndexForSuggestions",
            "SearchPlaceIndexForText",
        ],
        DenyReason::Paid,
    ),
    Group::defer(
        &["DescribeGeofenceCollection"],
        "Expansion requires request context (CollectionName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::deny(&["DescribeKey"], DenyReason::Secret),
    Group::defer(
        &["DescribeMap"],
        "Expansion requires request context (MapName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribePlaceIndex"],
        "Expansion requires request context (IndexName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeRouteCalculator"],
        "Expansion requires request context (CalculatorName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeTracker", "ListTrackerConsumers"],
        "Expansion requires request context (TrackerName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::deny(
        &[
            "GetDevicePosition",
            "GetDevicePositionHistory",
            "GetGeofence",
            "GetMapGlyphs",
            "GetMapSprites",
            "GetMapStyleDescriptor",
            "GetMapTile",
            "ListDevicePositions",
            "ListGeofences",
        ],
        DenyReason::Content,
    ),
    Group::defer(
        &["GetJob"],
        "Expansion requires request context (JobId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListJobs", "ListKeys"],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["VerifyDevicePosition"],
        "Expansion requires request context (TrackerName, DeviceState); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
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

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("location", GROUPS, RESOURCES)
}
