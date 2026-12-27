mod part_0;
use crate::overlay::{NameError, ServiceOverlay};

use super::lowering::{deferrals, reviewed};
use crate::classes::DenyReason;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "elastic-load-balancing-v2",
        "2026-11-15",
        "Automated Sol model review",
        &[part_0::operations],
        &[
            (
                DenyReason::Content,
                &[
                    "GetTrustStoreCaCertificatesBundle",
                    "GetTrustStoreRevocationContent",
                ],
            ),
            (
                DenyReason::Mutating,
                &[
                    "AddListenerCertificates",
                    "AddTags",
                    "AddTrustStoreRevocations",
                    "CreateListener",
                    "CreateLoadBalancer",
                    "CreateRule",
                    "CreateTargetGroup",
                    "CreateTrustStore",
                    "DeleteListener",
                    "DeleteLoadBalancer",
                    "DeleteRule",
                    "DeleteSharedTrustStoreAssociation",
                    "DeleteTargetGroup",
                    "DeleteTrustStore",
                    "DeregisterTargets",
                    "ModifyCapacityReservation",
                    "ModifyIpPools",
                    "ModifyListener",
                    "ModifyListenerAttributes",
                    "ModifyLoadBalancerAttributes",
                    "ModifyRule",
                    "ModifyTargetGroup",
                    "ModifyTargetGroupAttributes",
                    "ModifyTrustStore",
                    "RegisterTargets",
                    "RemoveListenerCertificates",
                    "RemoveTags",
                    "RemoveTrustStoreRevocations",
                    "SetIpAddressType",
                    "SetRulePriorities",
                    "SetSecurityGroups",
                    "SetSubnets",
                ],
            ),
            (DenyReason::ReferenceData, &["DescribeSSLPolicies"]),
        ],
        deferrals! {
            "DescribeCapacityReservation" => "DescribeCapacityReservationOutput has no LoadBalancerArn; binding DescribeLoadBalancers.LoadBalancerArn into the request is possible, but identity cannot reference that bound parent ARN for the singleton reservation configuration.",
            "DescribeListenerAttributes" => "Attributes contains only Key and Value and no ListenerArn; requires parent-input identity or listener-resource enrichment to avoid collisions across listeners.",
            "DescribeLoadBalancerAttributes" => "Attributes contains only Key and Value; identical keys occur on different load balancers. Requires request LoadBalancerArn in identity or enrichment of the parent resource rather than globally identifying an attribute by Key.",
            "DescribeTags" => "ResourceArns must cover load balancers, target groups, listeners, and rules; one from/path binding cannot union these sources or enrich their tags. Enabling only one ARN source would silently omit the others.",
            "DescribeTargetGroupAttributes" => "Attributes contains only Key and Value, without TargetGroupArn; requires identity using the request TargetGroupArn plus Key or enrichment of its parent target group to avoid cross-group collisions.",
            "DescribeTargetHealth" => "TargetHealthDescriptions lacks TargetGroupArn and TargetType. Requires bound parent ARN plus Target.Id and nullable Target.Port, Target.AvailabilityZone, Target.QuicServerId in identity, retained parent TargetType for instance/ip/lambda/alb relationships, and nullable composite-key support; item-only identity cannot preserve memberships across groups.",
            "GetResourcePolicy" => "Output contains only Policy and no ResourceArn. Requires request ResourceArn in singleton identity or parent trust-store policy enrichment; Policy text is mutable configuration, not a stable resource identity.",
        },
    )
}
