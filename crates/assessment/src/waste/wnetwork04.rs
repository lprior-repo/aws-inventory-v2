//! Network waste: unattached Network Firewall endpoints and unused accelerators.
//!
//! The executable core is shared with the formal proofs.  The public consumer
//! accepts only bound production CUR/offer estimates and content-addressed scope
//! evidence; raw rates, quantities, and provenance strings are not a pricing API.

#[cfg(inventory_verus)]
use vstd::prelude::{verus_spec, verus_verify};

#[path = "wnetwork04/decision.rs"]
mod decision;
pub use decision::{
    ACCELERATOR_POLICY, CheckId, CoreDecision, FIREWALL_POLICY, NetworkKind, NoMatchReason,
    NotAssessedReason, POLICIES, Policy, Protection, ProtectionBlock, ScopeState, policy,
};

#[path = "wnetwork04/consumer.rs"]
mod consumer;
pub use consumer::*;

#[cfg(all(test, not(inventory_verus)))]
#[path = "wnetwork04/tests.rs"]
mod tests;

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    pub const fn stable_id(self) -> &'static str {
        match self {
            Self::FirewallEndpoint => "aws-inventory-v2-aiwnetwork04/firewall-endpoint",
            Self::Accelerator => "aws-inventory-v2-aiwnetwork04/accelerator",
        }
    }

    pub const fn short_id(self) -> &'static str {
        match self {
            Self::FirewallEndpoint => "firewall-endpoint",
            Self::Accelerator => "accelerator",
        }
    }

    pub(crate) const fn finding_rule_id(self) -> &'static [u8] {
        match self {
            Self::FirewallEndpoint => b"aws.network.unattached-firewall-endpoint",
            Self::Accelerator => b"aws.network.unused-global-accelerator",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl NetworkKind {
    pub const fn aws_kind(self) -> &'static str {
        match self {
            Self::FirewallEndpoint => "AWS::NetworkFirewall::VpcEndpointAssociation",
            Self::Accelerator => "AWS::GlobalAccelerator::Accelerator",
            Self::Other => "Other",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl Policy {
    /// Canonical AWS API evidence. Complete dependency scope is separately
    /// required; a hygiene tag or a single successful describe is insufficient.
    pub const fn sources(self) -> &'static [&'static str] {
        match self.id {
            CheckId::FirewallEndpoint => &[
                "network-firewall:ListFirewalls",
                "network-firewall:ListVpcEndpointAssociations",
                "ec2:DescribeVpcEndpoints",
            ],
            CheckId::Accelerator => &[
                "global-accelerator:ListAccelerators",
                "global-accelerator:DescribeAccelerator",
                "global-accelerator:ListListeners",
                "global-accelerator:ListEndpointGroups",
            ],
        }
    }

    pub const fn unit(self) -> &'static str {
        match self.id {
            CheckId::FirewallEndpoint => "endpoint-hours",
            CheckId::Accelerator => "accelerator-hours",
        }
    }

    pub const fn evidenced_signal(self) -> &'static str {
        match self.id {
            CheckId::FirewallEndpoint => {
                "complete current association inventory marks the billed endpoint unattached"
            }
            CheckId::Accelerator => {
                "complete listener and endpoint-group scope shows no configured traffic path"
            }
        }
    }

    pub const fn dependency_scope(self) -> &'static str {
        match self.id {
            CheckId::FirewallEndpoint => {
                "all firewalls, firewall endpoints, and VPC endpoint associations"
            }
            CheckId::Accelerator => "all accelerators, listeners, and their endpoint groups",
        }
    }

    pub const fn exclusions(self) -> &'static [&'static str] {
        match self.id {
            CheckId::FirewallEndpoint => &[
                "attached or actively associated endpoints",
                "partial association or endpoint inventory",
                "protected or retained endpoints block cleanup guidance",
                "unknown protection state is not assessed",
            ],
            CheckId::Accelerator => &[
                "accelerators with listeners, endpoint groups, or active traffic paths",
                "partial listener or endpoint-group inventory",
                "protected or retained accelerators block cleanup guidance",
                "unknown protection state is not assessed",
            ],
        }
    }

    pub const fn remediation(self) -> &'static str {
        match self.id {
            CheckId::FirewallEndpoint => {
                "after owner approval and a fresh complete association check, remove the unattached endpoint association"
            }
            CheckId::Accelerator => {
                "after owner approval and a fresh complete listener and endpoint-group check, delete the unused accelerator"
            }
        }
    }
}
