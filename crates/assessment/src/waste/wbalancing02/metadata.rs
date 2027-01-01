use super::{BalancerKind, CheckId, PolicyExclusions, Signal, policy};

impl CheckId {
    pub const ALL: [Self; 2] = [Self::ZeroRequests, Self::ZeroConnections];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ZeroRequests => "aiwbalancing02.zero_requests_over_window",
            Self::ZeroConnections => "aiwbalancing02.zero_connections_over_window",
        }
    }

    #[must_use]
    pub const fn rule_id(self) -> &'static [u8] {
        self.as_str().as_bytes()
    }

    #[must_use]
    pub fn from_rule_id(rule_id: &[u8]) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.rule_id() == rule_id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyInfo {
    pub id: &'static str,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold: u64,
    pub lookback_ms: u64,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[must_use]
pub fn policy_info(id: CheckId) -> PolicyInfo {
    let policy = policy(id);
    PolicyInfo {
        id: id.as_str(),
        eligible_kind: match policy.eligible_kind {
            BalancerKind::Application => {
                "AWS::ElasticLoadBalancingV2::LoadBalancer/type=application"
            }
            BalancerKind::Network => "AWS::ElasticLoadBalancingV2::LoadBalancer/type=network",
            BalancerKind::Gateway | BalancerKind::Unknown => "none",
        },
        aws_source: "AWS CloudWatch",
        units: "Count summed over every bucket in the window",
        evidenced_signal: match policy.signal {
            Signal::Requests => "RequestCount: complete, conflict-free, verified zero",
            Signal::NewFlows => "NewFlowCount: complete, conflict-free, verified zero",
            Signal::Other => "none",
        },
        threshold: policy.threshold,
        lookback_ms: policy.lookback_ms,
        exclusions: match policy.exclusions {
            PolicyExclusions::ProtectionAndRetention => {
                "protection, retention, unknown scope/provenance, partial or conflicting evidence"
            }
        },
        remediation: "review dependencies, protection and retention; then remove only an eligible idle balancer",
    }
}
