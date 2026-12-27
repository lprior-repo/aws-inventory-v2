use super::support::{inventory_rows, kkey, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elastic-load-balancing",
        inventory_rows! {
            "DescribeLoadBalancers" => listed("LoadBalancerDescriptions", kkey(&["LoadBalancerName"]),
                tok2("Marker", "NextMarker"),
                &["LoadBalancerName", "DNSName", "CanonicalHostedZoneName", "CanonicalHostedZoneNameID", "VPCId"]),
        }?,
        &[super::s_elastic_load_balancing_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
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
