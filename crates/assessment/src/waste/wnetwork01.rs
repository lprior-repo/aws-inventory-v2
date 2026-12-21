//! Network hygiene policy: unassociated Elastic IPs and NAT gateways with no
//! route references. The pure decision core is shared with the production
//! consumer and the formal harness; pricing is resolved by the real p06 boundary.

mod decision;
pub use decision::*;

#[cfg(not(any(inventory_verus, flux)))]
mod consumer;
#[cfg(not(any(inventory_verus, flux)))]
pub use consumer::*;

/// Registration metadata is kept beside the numeric policy used by the core.
/// These strings are descriptive policy, never a substitute for evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyMetadata {
    pub policy: Policy,
    pub stable_id: &'static str,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

pub const POLICY_METADATA: [PolicyMetadata; 2] = [
    PolicyMetadata {
        policy: EIP_POLICY,
        stable_id: "wnetwork01.unassociated_elastic_ip",
        eligible_kind: "AWS::EC2::EIP",
        aws_source: "EC2 DescribeAddresses (complete dependency scope)",
        units: "scaled hours; USD scaled by 10^10",
        evidenced_signal: "association == Unassociated",
        threshold: "priced amount > 0 and >= 0.005 USD",
        lookback: "24 hours; observed_at == interval.end",
        exclusions: "associated addresses; missing or partial scope; missing or active counterexample evidence; protection or retention; unbound or unavailable price evidence",
        remediation: "owner review, then release only when protection and retention permit",
    },
    PolicyMetadata {
        policy: NAT_POLICY,
        stable_id: "wnetwork01.nat_without_route_references",
        eligible_kind: "AWS::EC2::NatGateway",
        aws_source: "EC2 DescribeNatGateways plus complete route-table scope",
        units: "scaled hours; USD scaled by 10^10",
        evidenced_signal: "route_reference_count == 0",
        threshold: "priced amount > 0 and >= 0.045 USD",
        lookback: "24 hours; observed_at == interval.end",
        exclusions: "NATs with route references; missing or partial scope; missing or active counterexample evidence; protection or retention; unbound or unavailable price evidence",
        remediation: "owner review, then delete only after route and dependency review permits",
    },
];

pub const fn metadata_for(check: CheckId) -> &'static PolicyMetadata {
    match check {
        CheckId::UnassociatedElasticIp => &POLICY_METADATA[0],
        CheckId::NatWithoutRouteReferences => &POLICY_METADATA[1],
    }
}

pub const fn stable_id(check: CheckId) -> &'static str {
    metadata_for(check).stable_id
}
