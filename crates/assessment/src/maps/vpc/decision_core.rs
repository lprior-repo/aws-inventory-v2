#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn relation_code_spec(relation: &str) -> u8 {
        if relation@ =~= "IN_VPC"@ { 1 }
        else if relation@ =~= "ASSOCIATED_WITH"@ { 2 }
        else if relation@ =~= "IN_SUBNET"@ { 3 }
        else if relation@ =~= "USES_NETWORK_INTERFACE"@ { 4 }
        else if relation@ =~= "USES_ROUTE_TABLE"@ { 5 }
        else { 0 }
    }

    pub(crate) open spec fn resource_code_spec(kind: &str) -> u8 {
        if kind@ =~= "AWS::EC2::CarrierGateway"@ { 1 }
        else if kind@ =~= "AWS::EC2::ClientVpnEndpoint"@ { 2 }
        else if kind@ =~= "AWS::EC2::InstanceConnectEndpoint"@ { 3 }
        else if kind@ =~= "AWS::EC2::LocalGatewayRouteTableVPCAssociation"@ { 4 }
        else if kind@ =~= "AWS::EC2::NatGateway"@ { 5 }
        else if kind@ =~= "AWS::EC2::NetworkAcl"@ { 6 }
        else if kind@ =~= "AWS::EC2::NetworkInterface"@ { 7 }
        else if kind@ =~= "AWS::EC2::RouteTable"@ { 8 }
        else if kind@ =~= "AWS::EC2::SecurityGroup"@ { 9 }
        else if kind@ =~= "AWS::EC2::SecurityGroupVpcAssociation"@ { 10 }
        else if kind@ =~= "AWS::EC2::Subnet"@ { 11 }
        else if kind@ =~= "AWS::EC2::TransitGatewayVpcAttachment"@ { 12 }
        else if kind@ =~= "AWS::EC2::VPCEndpoint"@ { 13 }
        else if kind@ =~= "AWS::ElasticLoadBalancingV2::LoadBalancer"@ { 14 }
        else if kind@ =~= "AWS::ElasticLoadBalancingV2::TargetGroup"@ { 15 }
        else if kind@ =~= "AWS::RDS::ClusterSnapshot"@ { 16 }
        else if kind@ =~= "AWS::RDS::DBProxy"@ { 17 }
        else if kind@ =~= "AWS::RDS::DBProxyEndpoint"@ { 18 }
        else if kind@ =~= "AWS::RDS::DBSubnetGroup"@ { 19 }
        else if kind@ =~= "AWS::Route53Profiles::ProfileAssociation"@ { 20 }
        else if kind@ =~= "AWS::Route53Resolver::FirewallRuleGroupAssociation"@ { 21 }
        else if kind@ =~= "AWS::Route53Resolver::ResolverQueryLoggingConfigAssociation"@ { 22 }
        else if kind@ =~= "AWS::Route53Resolver::ResolverRuleAssociation"@ { 23 }
        else if kind@ =~= "AWS::EKS::Cluster"@ { 24 }
        else if kind@ =~= "AWS::EC2::EIP"@ { 25 }
        else if kind@ =~= "AWS::EC2::TrafficMirrorSession"@ { 26 }
        else if kind@ =~= "AWS::EC2::TrafficMirrorTarget"@ { 27 }
        else if kind@ =~= "AWS::EC2::VerifiedAccessEndpoint"@ { 28 }
        else if kind@ =~= "AWS::EC2::VPC"@ { 29 }
        else { 0 }
    }

    pub(crate) open spec fn relation_admitted_codes_spec(
        relation_code: u8,
        source_code: u8,
        target_code: u8,
    ) -> bool {
        (relation_code == 1 && 1 <= source_code && source_code <= 19 && target_code == 29)
            || (relation_code == 2 && 20 <= source_code && source_code <= 23 && target_code == 29)
            || (relation_code == 3 && (source_code == 3 || source_code == 5 || source_code == 7 || source_code == 24) && target_code == 11)
            || (relation_code == 4 && 25 <= source_code && source_code <= 28 && target_code == 7)
            || (relation_code == 5 && source_code == 5 && target_code == 8)
    }

    pub(crate) open spec fn is_vpc_kind_spec(kind: &str) -> bool {
        resource_code_spec(kind) == 29
    }

    pub(crate) open spec fn relation_admitted_spec(
        relation: &str,
        source_kind: &str,
        target_kind: &str,
    ) -> bool {
        let relation_code = relation_code_spec(relation);
        let source_code = resource_code_spec(source_kind);
        let target_code = resource_code_spec(target_kind);
        (relation_code == 1 && 1 <= source_code && source_code <= 19 && target_code == 29)
            || (relation_code == 2 && 20 <= source_code && source_code <= 23 && target_code == 29)
            || (relation_code == 3 && (source_code == 3 || source_code == 5 || source_code == 7 || source_code == 24) && target_code == 11)
            || (relation_code == 4 && 25 <= source_code && source_code <= 28 && target_code == 7)
            || (relation_code == 5 && source_code == 5 && target_code == 8)
    }

    pub(crate) open spec fn membership_authoritative_spec(
        sweep_complete: bool,
        full_mode: bool,
        source_covered: bool,
    ) -> bool {
        sweep_complete && full_mode && source_covered
    }

    pub(crate) open spec fn edge_admitted_spec(
        source_is_member: bool,
        target_is_member: bool,
        topology_relation: bool,
        crosses_vpc: bool,
    ) -> bool {
        topology_relation && !crosses_vpc && (source_is_member || target_is_member)
    }

    pub closed spec fn projection_admitted_spec(
        recorded_relation: bool,
        source_is_member: bool,
        target_is_member: bool,
        endpoint_evidence_admissible: bool,
        crosses_vpc: bool,
    ) -> bool {
        recorded_relation
            && (source_is_member || target_is_member)
            && endpoint_evidence_admissible
            && !crosses_vpc
    }

    pub proof fn projection_admission_sound()
        ensures forall|recorded_relation: bool, source_is_member: bool,
            target_is_member: bool, endpoint_evidence_admissible: bool, crosses_vpc: bool|
            projection_admitted_spec(recorded_relation, source_is_member, target_is_member,
                endpoint_evidence_admissible, crosses_vpc)
                <==> recorded_relation
                    && (source_is_member || target_is_member)
                    && endpoint_evidence_admissible
                    && !crosses_vpc,
    {
    }

    pub(crate) proof fn reveal_relation_code_literals() {
        reveal_strlit("IN_VPC");
        reveal_strlit("ASSOCIATED_WITH");
        reveal_strlit("IN_SUBNET");
        reveal_strlit("USES_NETWORK_INTERFACE");
        reveal_strlit("USES_ROUTE_TABLE");
    }

    pub(crate) proof fn reveal_resource_code_literals() {
        reveal_strlit("AWS::EC2::CarrierGateway");
        reveal_strlit("AWS::EC2::ClientVpnEndpoint");
        reveal_strlit("AWS::EC2::InstanceConnectEndpoint");
        reveal_strlit("AWS::EC2::LocalGatewayRouteTableVPCAssociation");
        reveal_strlit("AWS::EC2::NatGateway");
        reveal_strlit("AWS::EC2::NetworkAcl");
        reveal_strlit("AWS::EC2::NetworkInterface");
        reveal_strlit("AWS::EC2::RouteTable");
        reveal_strlit("AWS::EC2::SecurityGroup");
        reveal_strlit("AWS::EC2::SecurityGroupVpcAssociation");
        reveal_strlit("AWS::EC2::Subnet");
        reveal_strlit("AWS::EC2::TransitGatewayVpcAttachment");
        reveal_strlit("AWS::EC2::VPCEndpoint");
        reveal_strlit("AWS::ElasticLoadBalancingV2::LoadBalancer");
        reveal_strlit("AWS::ElasticLoadBalancingV2::TargetGroup");
        reveal_strlit("AWS::RDS::ClusterSnapshot");
        reveal_strlit("AWS::RDS::DBProxy");
        reveal_strlit("AWS::RDS::DBProxyEndpoint");
        reveal_strlit("AWS::RDS::DBSubnetGroup");
        reveal_strlit("AWS::Route53Profiles::ProfileAssociation");
        reveal_strlit("AWS::Route53Resolver::FirewallRuleGroupAssociation");
        reveal_strlit("AWS::Route53Resolver::ResolverQueryLoggingConfigAssociation");
        reveal_strlit("AWS::Route53Resolver::ResolverRuleAssociation");
        reveal_strlit("AWS::EKS::Cluster");
        reveal_strlit("AWS::EC2::EIP");
        reveal_strlit("AWS::EC2::TrafficMirrorSession");
        reveal_strlit("AWS::EC2::TrafficMirrorTarget");
        reveal_strlit("AWS::EC2::VerifiedAccessEndpoint");
        reveal_strlit("AWS::EC2::VPC");
    }

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left@ == right@),))]
fn bytes_equal(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            left.len() == right.len(),
            index <= left.len(),
            forall|i: int| 0 <= i < index ==> left@[i] == right@[i],
        decreases left.len().saturating_sub(index),
    ))]
    while index < left.len() {
        let (Some(left_byte), Some(right_byte)) = (left.get(index), right.get(index)) else {
            return false;
        };
        if *left_byte != *right_byte {
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { assert(left@ =~= right@); }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left@ =~= right@),))]
#[cfg_attr(flux, flux::sig(fn(left: &str, right: &str) -> bool))]
fn text_equal(left: &str, right: &str) -> bool {
    let equal = bytes_equal(left.as_bytes(), right.as_bytes());
    #[cfg(inventory_verus)]
    proof! {
        assert(equal == (left.spec_bytes() == right.spec_bytes()));
        vstd::utf8::encode_utf8_decode_utf8(left@);
        vstd::utf8::encode_utf8_decode_utf8(right@);
        assert((left@ =~= right@) == equal);
    }
    equal
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == is_vpc_kind_spec(kind),))]
pub(crate) fn is_vpc_kind(kind: &str) -> bool {
    resource_code(kind) == 29
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == relation_code_spec(relation),))]
#[cfg_attr(flux, flux::sig(fn(&str) -> u8{v: v <= 5}))]
pub(crate) fn relation_code(relation: &str) -> u8 {
    #[cfg(inventory_verus)]
    proof! { reveal_relation_code_literals(); }
    if text_equal(relation, "IN_VPC") {
        return 1;
    }
    if text_equal(relation, "ASSOCIATED_WITH") {
        return 2;
    }
    if text_equal(relation, "IN_SUBNET") {
        return 3;
    }
    if text_equal(relation, "USES_NETWORK_INTERFACE") {
        return 4;
    }
    if text_equal(relation, "USES_ROUTE_TABLE") {
        return 5;
    }
    0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == resource_code_spec(kind),))]
#[cfg_attr(flux, flux::sig(fn(&str) -> u8{v: v <= 29}))]
pub(crate) fn resource_code(kind: &str) -> u8 {
    #[cfg(inventory_verus)]
    proof! { reveal_resource_code_literals(); }
    if text_equal(kind, "AWS::EC2::CarrierGateway") {
        return 1;
    }
    if text_equal(kind, "AWS::EC2::ClientVpnEndpoint") {
        return 2;
    }
    if text_equal(kind, "AWS::EC2::InstanceConnectEndpoint") {
        return 3;
    }
    if text_equal(kind, "AWS::EC2::LocalGatewayRouteTableVPCAssociation") {
        return 4;
    }
    if text_equal(kind, "AWS::EC2::NatGateway") {
        return 5;
    }
    if text_equal(kind, "AWS::EC2::NetworkAcl") {
        return 6;
    }
    if text_equal(kind, "AWS::EC2::NetworkInterface") {
        return 7;
    }
    if text_equal(kind, "AWS::EC2::RouteTable") {
        return 8;
    }
    if text_equal(kind, "AWS::EC2::SecurityGroup") {
        return 9;
    }
    if text_equal(kind, "AWS::EC2::SecurityGroupVpcAssociation") {
        return 10;
    }
    if text_equal(kind, "AWS::EC2::Subnet") {
        return 11;
    }
    if text_equal(kind, "AWS::EC2::TransitGatewayVpcAttachment") {
        return 12;
    }
    if text_equal(kind, "AWS::EC2::VPCEndpoint") {
        return 13;
    }
    if text_equal(kind, "AWS::ElasticLoadBalancingV2::LoadBalancer") {
        return 14;
    }
    if text_equal(kind, "AWS::ElasticLoadBalancingV2::TargetGroup") {
        return 15;
    }
    if text_equal(kind, "AWS::RDS::ClusterSnapshot") {
        return 16;
    }
    if text_equal(kind, "AWS::RDS::DBProxy") {
        return 17;
    }
    if text_equal(kind, "AWS::RDS::DBProxyEndpoint") {
        return 18;
    }
    if text_equal(kind, "AWS::RDS::DBSubnetGroup") {
        return 19;
    }
    if text_equal(kind, "AWS::Route53Profiles::ProfileAssociation") {
        return 20;
    }
    if text_equal(kind, "AWS::Route53Resolver::FirewallRuleGroupAssociation") {
        return 21;
    }
    if text_equal(
        kind,
        "AWS::Route53Resolver::ResolverQueryLoggingConfigAssociation",
    ) {
        return 22;
    }
    if text_equal(kind, "AWS::Route53Resolver::ResolverRuleAssociation") {
        return 23;
    }
    if text_equal(kind, "AWS::EKS::Cluster") {
        return 24;
    }
    if text_equal(kind, "AWS::EC2::EIP") {
        return 25;
    }
    if text_equal(kind, "AWS::EC2::TrafficMirrorSession") {
        return 26;
    }
    if text_equal(kind, "AWS::EC2::TrafficMirrorTarget") {
        return 27;
    }
    if text_equal(kind, "AWS::EC2::VerifiedAccessEndpoint") {
        return 28;
    }
    if text_equal(kind, "AWS::EC2::VPC") {
        return 29;
    }
    0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == relation_admitted_codes_spec(relation, source, target),))]
#[cfg_attr(flux, flux::sig(fn(relation: u8, source: u8, target: u8) -> bool[
    (relation == 1 && (source == 1 || source == 2 || source == 3 || source == 4 || source == 5 || source == 6 || source == 7 || source == 8 || source == 9 || source == 10 || source == 11 || source == 12 || source == 13 || source == 14 || source == 15 || source == 16 || source == 17 || source == 18 || source == 19) && target == 29)
    || (relation == 2 && (source == 20 || source == 21 || source == 22 || source == 23) && target == 29)
    || (relation == 3 && (source == 3 || source == 5 || source == 7 || source == 24) && target == 11)
    || (relation == 4 && (source == 25 || source == 26 || source == 27 || source == 28) && target == 7)
    || (relation == 5 && source == 5 && target == 8)
]))]
fn relation_admitted_codes(relation: u8, source: u8, target: u8) -> bool {
    (relation == 1 && (1..=19).contains(&source) && target == 29)
        || (relation == 2 && (20..=23).contains(&source) && target == 29)
        || (relation == 3
            && (source == 3 || source == 5 || source == 7 || source == 24)
            && target == 11)
        || (relation == 4 && (25..=28).contains(&source) && target == 7)
        || (relation == 5 && source == 5 && target == 8)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == relation_admitted_spec(relation, source_kind, target_kind),))]
#[cfg_attr(flux, flux::sig(fn(relation: &str, source_kind: &str, target_kind: &str) -> bool))]
pub(crate) fn relation_admitted(relation: &str, source_kind: &str, target_kind: &str) -> bool {
    relation_admitted_codes(
        relation_code(relation),
        resource_code(source_kind),
        resource_code(target_kind),
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == membership_authoritative_spec(sweep_complete, full_mode, source_covered),
))]
#[cfg_attr(flux, flux::sig(fn(sweep_complete: bool, full_mode: bool, source_covered: bool) -> bool[
    sweep_complete && full_mode && source_covered
]))]
pub(crate) fn membership_authoritative(
    sweep_complete: bool,
    full_mode: bool,
    source_covered: bool,
) -> bool {
    sweep_complete && full_mode && source_covered
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == edge_admitted_spec(source_is_member, target_is_member, topology_relation, crosses_vpc),
))]
#[cfg_attr(flux, flux::sig(fn(source_is_member: bool, target_is_member: bool, topology_relation: bool, crosses_vpc: bool) -> bool[
    topology_relation && !crosses_vpc && (source_is_member || target_is_member)
]))]
pub(crate) fn edge_admitted(
    source_is_member: bool,
    target_is_member: bool,
    topology_relation: bool,
    crosses_vpc: bool,
) -> bool {
    topology_relation && !crosses_vpc && (source_is_member || target_is_member)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == projection_admitted_spec(
        recorded_relation,
        source_is_member,
        target_is_member,
        endpoint_evidence_admissible,
        crosses_vpc,
    ) && (!result || recorded_relation),
))]
#[cfg_attr(flux, flux::sig(fn(
    recorded_relation: bool,
    source_is_member: bool,
    target_is_member: bool,
    endpoint_evidence_admissible: bool,
    crosses_vpc: bool,
) -> bool[
    recorded_relation
        && (source_is_member || target_is_member)
        && endpoint_evidence_admissible
        && !crosses_vpc
]))]
pub(crate) fn projection_admitted(
    recorded_relation: bool,
    source_is_member: bool,
    target_is_member: bool,
    endpoint_evidence_admissible: bool,
    crosses_vpc: bool,
) -> bool {
    recorded_relation
        && (source_is_member || target_is_member)
        && endpoint_evidence_admissible
        && !crosses_vpc
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RouteCoverageDecision {
    #[cfg_attr(flux, flux::variant(RouteCoverageDecision[0]))]
    Unobserved,
    #[cfg_attr(flux, flux::variant(RouteCoverageDecision[1]))]
    Partial,
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn route_coverage_spec(has_route_evidence: bool) -> RouteCoverageDecision {
        if has_route_evidence {
            RouteCoverageDecision::Partial
        } else {
            RouteCoverageDecision::Unobserved
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == route_coverage_spec(has_route_evidence),
))]
#[cfg_attr(flux, flux::sig(fn(has_route_evidence: bool) -> RouteCoverageDecision[
    if has_route_evidence { 1 } else { 0 }
]))]
pub(crate) fn classify_route_coverage(has_route_evidence: bool) -> RouteCoverageDecision {
    if has_route_evidence {
        RouteCoverageDecision::Partial
    } else {
        RouteCoverageDecision::Unobserved
    }
}
