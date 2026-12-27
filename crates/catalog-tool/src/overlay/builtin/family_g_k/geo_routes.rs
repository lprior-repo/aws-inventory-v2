reviewed_service! {
    "geo-routes", vec![];
    defer "Route, isoline, matrix, waypoint and GPS computations are billed data-plane products, not account resource enumeration; none is callable." => [];
    Paid => [
        CalculateIsolines CalculateRouteMatrix CalculateRoutes OptimizeWaypoints SnapToRoads
    ];
}
