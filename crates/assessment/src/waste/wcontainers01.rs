//! Containers waste policy metadata and intake boundary.
//!
//! The pure decision core is kept separate so standalone Verus and Flux
//! harnesses do not pull in the intake module's crate dependencies.
pub mod flux_core;
pub use flux_core::*;

/// Table-driven policy metadata consumed by the local intake and reviewers.
/// The pure core accepts an explicit threshold so either-side boundary tests
/// can exercise the same production decision without changing the table.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct ContainersPolicy {
    pub id: &'static str,
    pub subject: SubjectKind,
    pub catalog_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold_usd_micros: i128,
    pub lookback_hours: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const CONTAINERS_POLICIES: [ContainersPolicy; 2] = [
    ContainersPolicy {
        id: "wcontainers01.idle_eks_node_group",
        subject: SubjectKind::EksNodeGroup,
        catalog_kind: "AWS::EKS::Nodegroup",
        aws_source: "AWS CloudWatch node-group utilization; no supported EKS node-group price offer in the published catalog",
        units: "utilization percent; node count; monthly savings unpriced",
        signal: "average utilization <= 5% over the proven interval",
        threshold_usd_micros: 100,
        lookback_hours: "1..=744 hours",
        exclusions: "active utilization, missing/invalid evidence, protection or retention",
        remediation: "reclaim the proven idle node-group capacity after ownership review",
    },
    ContainersPolicy {
        id: "wcontainers01.low_requested_cpu",
        subject: SubjectKind::EcsService,
        catalog_kind: "AWS::ECS::Service",
        aws_source: "ECS task definition requested CPU units; CloudWatch AWS/ECS service CPUUtilization Average (ClusterName+ServiceName); no supported ECS service price offer in the published catalog",
        units: "ECS CPU units (1024/vCPU); basis points of requested CPU (10000=100%); monthly savings unpriced",
        signal: "requested CPU > 0 and measured average utilization < 100% over the proven interval",
        threshold_usd_micros: 100,
        lookback_hours: "1..=744 hours",
        exclusions: "zero requested CPU, utilization >= 100%, missing/invalid evidence, protection or retention",
        remediation: "right-size the proven excess requested CPU after workload review",
    },
];

#[cfg(not(inventory_verus))]
pub const fn policy(check: CheckId) -> &'static ContainersPolicy {
    match check {
        CheckId::IdleEksNodeGroup => &CONTAINERS_POLICIES[0],
        CheckId::LowRequestedCpu => &CONTAINERS_POLICIES[1],
    }
}

#[cfg(not(inventory_verus))]
pub fn assess(check: CheckId, ev: ContainersEvidence) -> Classification {
    classify(check, ev, policy(check).threshold_usd_micros)
}

#[cfg(not(inventory_verus))]
pub mod intake;

#[cfg(test)]
mod tests {
    use super::*;
    include!("wcontainers01/tests.rs");
}

#[cfg(kani)]
mod kani_proofs;

#[cfg(all(test, not(inventory_verus)))]
mod intake_tests {
    use super::intake::tests_plain::*;
    use super::*;
    include!("wcontainers01/intake_tests.rs");
}
