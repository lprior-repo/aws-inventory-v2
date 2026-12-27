service_decisions! {
    defer {
        ListRoutingControls => "Data-plane API requires a cluster endpoint from recovery-control-config DescribeCluster.ClusterEndpoints rather than the fixed regional endpoint. The current route catalog has no parent-derived endpoint injection; the configuration API ListRoutingControls is the safe root.",
    }
    deny {
        Mutating => [UpdateRoutingControlState, UpdateRoutingControlStates],
    }
}
