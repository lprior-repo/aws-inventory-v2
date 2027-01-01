pub mod flux_core;
pub use flux_core::*;

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct ContainersPolicy {
    pub id: &'static str,
    pub subject: SubjectKind,
    pub catalog_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold: &'static str,
    pub lookback_hours: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
    pub hygiene_only: bool,
    pub economic_claim: &'static str,
    pub shared_cost_attribution: &'static str,
}

#[cfg(not(inventory_verus))]
pub const CONTAINERS_POLICIES: [ContainersPolicy; 2] = [
    ContainersPolicy {
        id: "wcontainers01.idle_eks_node_group",
        subject: SubjectKind::EksNodeGroup,
        catalog_kind: "AWS::EKS::Nodegroup",
        aws_source: "EKS ListNodegroups/DescribeNodegroup plus complete Kubernetes pod-placement inventory over 30 days",
        units: "maximum non-system pods scheduled on desired nodes during the 30-day window",
        signal: "zero non-system pods on desired nodes throughout the complete 30-day window; ignore system and managed add-on pods",
        threshold: "maximum non-system pod count = 0",
        lookback_hours: "720 hours",
        exclusions: "system and managed add-on pods; missing placement page, incomplete coverage, protection or retention",
        remediation: "review desired capacity and workload placement before changing the node group",
        hygiene_only: true,
        economic_claim: "no avoidable savings without an evidenced billed quantity and matching quote",
        shared_cost_attribution: "nodegroup cost is attributed once across all pod-placement checks",
    },
    ContainersPolicy {
        id: "wcontainers01.low_requested_cpu",
        subject: SubjectKind::KubernetesPod,
        catalog_kind: "AWS::Kubernetes::Pod",
        aws_source: "Kubernetes pod CPU request plus complete 30-day pod CPU metrics",
        units: "requested and p95 used CPU in millicores over 30 days",
        signal: "p95 used CPU is at most 20% of positive requested CPU over 30 complete days",
        threshold: "p95 CPU / requested CPU <= 20%",
        lookback_hours: "720 hours",
        exclusions: "guaranteed QoS/SLO headroom; missing or incomplete telemetry; missing request; protection or retention",
        remediation: "exclude guaranteed QoS and SLO headroom; review and right-size only after workload load testing",
        hygiene_only: true,
        economic_claim: "no avoidable savings without an evidenced billed quantity and matching quote",
        shared_cost_attribution: "CPU cost is attributed once across all policy findings",
    },
];

#[cfg(not(inventory_verus))]
#[must_use]
pub const fn policy(check: CheckId) -> &'static ContainersPolicy {
    match check {
        CheckId::IdleEksNodeGroup => &CONTAINERS_POLICIES[0],
        CheckId::LowRequestedCpu => &CONTAINERS_POLICIES[1],
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn assess(check: CheckId, ev: ContainersEvidence) -> Classification {
    classify(check, ev, 0)
}

#[cfg(not(inventory_verus))]
pub mod intake;

#[cfg(test)]
mod tests {
    use super::*;
    include!("wcontainers01/tests.rs");
}

#[cfg(all(test, not(inventory_verus)))]
mod intake_tests {
    use super::intake::tests_plain::*;
    use super::*;
    include!("wcontainers01/intake_tests.rs");
}
