use super::support::{Review, inventory_rows, kkey, tok2};

service_policy! {
    "elastic-load-balancing", inventory_rows! {
        "DescribeLoadBalancers" => listed("LoadBalancerDescriptions", kkey(&["LoadBalancerName"]),
            tok2("Marker", "NextMarker"),
            &["LoadBalancerName", "DNSName", "CanonicalHostedZoneName", "CanonicalHostedZoneNameID", "VPCId"]),
    }?;
    defer {
        DescribeAccountLimits => Review::Summary("Describes the current Elastic Load Balancing resource limits for your AWS account."),
        DescribeLoadBalancerPolicies => Review::Summary("Describes the specified policies."),
        DescribeLoadBalancerPolicyTypes => Review::Summary("Describes the specified load balancer policy types or all load balancer policy types."),
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    AddTags, ApplySecurityGroupsToLoadBalancer, AttachLoadBalancerToSubnets, ConfigureHealthCheck,
    CreateAppCookieStickinessPolicy, CreateLBCookieStickinessPolicy, CreateLoadBalancer,
    CreateLoadBalancerListeners, CreateLoadBalancerPolicy, DeleteLoadBalancer,
    DeleteLoadBalancerListeners, DeleteLoadBalancerPolicy, DeregisterInstancesFromLoadBalancer,
    DescribeInstanceHealth, DescribeLoadBalancerAttributes, DescribeTags,
    DetachLoadBalancerFromSubnets, DisableAvailabilityZonesForLoadBalancer,
    EnableAvailabilityZonesForLoadBalancer, ModifyLoadBalancerAttributes,
    RegisterInstancesWithLoadBalancer, RemoveTags, SetLoadBalancerListenerSSLCertificate,
    SetLoadBalancerPoliciesForBackendServer, SetLoadBalancerPoliciesOfListener,
}
