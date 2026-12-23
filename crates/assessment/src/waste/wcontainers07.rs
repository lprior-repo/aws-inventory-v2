#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    EmptyEcsCapacityProvider,
    UnreferencedEcrLayerBytes,
}

impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::EmptyEcsCapacityProvider => "containers.empty_ecs_capacity_provider",
            CheckId::UnreferencedEcrLayerBytes => "containers.unreferenced_ecr_layer_bytes",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectKind {
    EcsCapacityProvider,
    EcrRepository,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubjectEvidence {
    pub kind: SubjectKind,
    pub scope_observed: Option<bool>,
    pub active_instances: Option<i128>,
    pub service_references: Option<i128>,
    pub referenced: Option<bool>,
    pub unreferenced_bytes: Option<i128>,
    pub observation_window_days: Option<i128>,
    pub scheduled_scaling: Option<bool>,
    pub standby: Option<bool>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub check: CheckId,
    pub stable_id: &'static str,
    pub eligible_kind: SubjectKind,
    pub rule_id: &'static [u8],
    pub resource_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub predicate: &'static str,
    pub observation_window: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
    pub pricing: &'static str,
}

#[cfg(not(inventory_verus))]
pub const POLICY_TABLE: [Policy; 2] = [
    Policy {
        check: CheckId::EmptyEcsCapacityProvider,
        stable_id: CheckId::EmptyEcsCapacityProvider.as_str(),
        eligible_kind: SubjectKind::EcsCapacityProvider,
        rule_id: b"containers.empty_ecs_capacity_provider",
        resource_kind: "AWS::ECS::CapacityProvider",
        aws_source: "AWS ECS capacity-provider, service and task observations",
        units: "active instances, active service references, observation days",
        evidenced_signal: "zero associated active instances AND zero service references for 30 days",
        predicate: "zero associated active instances and zero service references",
        observation_window: "30 complete days",
        exclusions: "active service reference, scheduled scaling or standby, incomplete service inventory",
        remediation: "review service references and scheduled scaling/standby before removing the provider",
        pricing: "not assessed for savings; no direct charge",
    },
    Policy {
        check: CheckId::UnreferencedEcrLayerBytes,
        stable_id: CheckId::UnreferencedEcrLayerBytes.as_str(),
        eligible_kind: SubjectKind::EcrRepository,
        rule_id: b"containers.unreferenced_ecr_layer_bytes",
        resource_kind: "AWS::ECR::Repository",
        aws_source: "AWS ECR image manifests and complete registry pagination",
        units: "unique unreferenced layer bytes and billed GB-month",
        evidenced_signal: "positive layer bytes with no manifest references across all repositories and tags",
        predicate: "positive unique layer bytes with no manifest references",
        observation_window: "current complete registry observation",
        exclusions: "any manifest reference or incomplete repository/tag pagination",
        remediation: "review image references and lifecycle retention with the owner before cleanup",
        pricing: "not assessed for savings: no verified dated, regional ECR Standard offer/dimension quote is wired to this policy",
    },
];

#[cfg(not(inventory_verus))]
pub fn policy(check: CheckId) -> &'static Policy {
    let [provider, ecr] = &POLICY_TABLE;
    match check {
        CheckId::EmptyEcsCapacityProvider => provider,
        CheckId::UnreferencedEcrLayerBytes => ecr,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    MissingTaskCount,
    MissingObservationWindow,
    MissingUnreferencedBytes,
    MissingManifestReference,
    MissingExclusionStatus,
    MissingScope,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Finding,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn provider_is_empty_spec(subject: SubjectEvidence) -> bool {
        match (
            subject.active_instances,
            subject.service_references,
            subject.observation_window_days,
        ) {
            (Some(instances), Some(services), Some(days)) => {
                instances == 0 && services == 0 && days >= 30
            }
            _ => false,
        }
    }

    pub open spec fn provider_classification_spec(
        subject: SubjectEvidence,
    ) -> Classification {
        if subject.scope_observed != Some(true) {
            Classification::NotAssessed(NotAssessedReason::MissingScope)
        } else {
            match (subject.active_instances, subject.service_references) {
                (Some(instances), Some(services)) => {
                    match subject.observation_window_days {
                        Some(days) => {
                            match (subject.scheduled_scaling, subject.standby) {
                                (Some(scheduled), Some(standby)) => {
                                    if instances < 0 || services < 0 || days < 0 {
                                        Classification::NotAssessed(
                                            NotAssessedReason::InvalidQuantity,
                                        )
                                    } else if scheduled || standby {
                                        Classification::NotEligible
                                    } else if provider_is_empty_spec(subject) {
                                        Classification::Finding
                                    } else {
                                        Classification::NotEligible
                                    }
                                }
                                _ => Classification::NotAssessed(
                                    NotAssessedReason::MissingExclusionStatus,
                                ),
                            }
                        }
                        None => Classification::NotAssessed(
                            NotAssessedReason::MissingObservationWindow,
                        ),
                    }
                }
                _ => Classification::NotAssessed(NotAssessedReason::MissingTaskCount),
            }
        }
    }

    pub open spec fn ecr_classification_spec(subject: SubjectEvidence) -> Classification {
        if subject.scope_observed != Some(true) {
            Classification::NotAssessed(NotAssessedReason::MissingScope)
        } else {
            match (subject.unreferenced_bytes, subject.referenced) {
                (None, _) => Classification::NotAssessed(
                    NotAssessedReason::MissingUnreferencedBytes,
                ),
                (Some(_), None) => Classification::NotAssessed(
                    NotAssessedReason::MissingManifestReference,
                ),
                (Some(bytes), Some(referenced)) => {
                    if bytes < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else if bytes > 0 && !referenced {
                        Classification::Finding
                    } else {
                        Classification::NotEligible
                    }
                }
            }
        }
    }

    pub open spec fn classify_spec(
        check: CheckId,
        subject: SubjectEvidence,
    ) -> Classification {
        match (check, subject.kind) {
            (CheckId::EmptyEcsCapacityProvider, SubjectKind::EcsCapacityProvider) => {
                provider_classification_spec(subject)
            }
            (CheckId::UnreferencedEcrLayerBytes, SubjectKind::EcrRepository) => {
                ecr_classification_spec(subject)
            }
            _ => Classification::NotEligible,
        }
    }
}

#[path = "wcontainers07/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, subject),
))]
pub fn classify(check: CheckId, subject: SubjectEvidence) -> Classification {
    let result = match (check, subject.kind) {
        (CheckId::EmptyEcsCapacityProvider, SubjectKind::EcsCapacityProvider) => {
            if subject.scope_observed != Some(true) {
                return Classification::NotAssessed(NotAssessedReason::MissingScope);
            }
            let (Some(instances), Some(references)) =
                (subject.active_instances, subject.service_references)
            else {
                return Classification::NotAssessed(NotAssessedReason::MissingTaskCount);
            };
            let Some(window_days) = subject.observation_window_days else {
                return Classification::NotAssessed(NotAssessedReason::MissingObservationWindow);
            };
            let (Some(scheduled), Some(standby)) = (subject.scheduled_scaling, subject.standby)
            else {
                return Classification::NotAssessed(NotAssessedReason::MissingExclusionStatus);
            };
            if instances < 0 || references < 0 || window_days < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            if scheduled || standby {
                return Classification::NotEligible;
            }
            if flux_core::provider_is_unused(instances, references, window_days) {
                Classification::Finding
            } else {
                Classification::NotEligible
            }
        }
        (CheckId::UnreferencedEcrLayerBytes, SubjectKind::EcrRepository) => {
            if subject.scope_observed != Some(true) {
                return Classification::NotAssessed(NotAssessedReason::MissingScope);
            }
            let Some(bytes) = subject.unreferenced_bytes else {
                return Classification::NotAssessed(NotAssessedReason::MissingUnreferencedBytes);
            };
            let Some(referenced) = subject.referenced else {
                return Classification::NotAssessed(NotAssessedReason::MissingManifestReference);
            };
            if bytes < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            if flux_core::ecr_layer_unreferenced(bytes, referenced) {
                Classification::Finding
            } else {
                Classification::NotEligible
            }
        }
        _ => Classification::NotEligible,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, subject)) by {
            reveal(classify_spec);
            reveal(provider_classification_spec);
            reveal(ecr_classification_spec);
            reveal(provider_is_empty_spec);
        }
    }
    result
}

#[cfg(not(inventory_verus))]
#[path = "wcontainers07/inventory.rs"]
pub mod inventory;

#[cfg(not(inventory_verus))]
#[path = "wcontainers07/savings_projection.rs"]
pub mod savings_projection;

#[cfg(test)]
#[path = "wcontainers07/tests.rs"]
mod tests;
