#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    EmptyEcsCapacityProvider,
    UnreferencedEcrLayerBytes,
}

impl CheckId {
    #[must_use]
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
pub enum Observed<T> {
    Known(T),
    Missing,
    Partial,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubjectEvidence {
    pub kind: SubjectKind,
    pub scope_observed: Observed<bool>,
    pub active_instances: Observed<i128>,
    pub service_references: Observed<i128>,
    pub referenced: Observed<bool>,
    pub unreferenced_bytes: Observed<i128>,
    pub observation_window_days: Observed<i128>,
    pub scheduled_scaling: Observed<bool>,
    pub standby: Observed<bool>,
}

#[cfg(not(inventory_verus))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FindingLogError {
    #[error("observation subject key must equal resource id")]
    SubjectKeyMismatch,
    #[error(transparent)]
    Fact(#[from] crate::evidence::fact::FactError),
}

#[cfg(not(inventory_verus))]
#[derive(Debug, Default)]
pub struct AccountRegionFindingLogs {
    logs: std::collections::BTreeMap<
        (
            inventory_core::inventory::AccountId,
            inventory_core::inventory::Region,
        ),
        crate::evidence::fact::FindingLog,
    >,
}

#[cfg(not(inventory_verus))]
impl AccountRegionFindingLogs {
    pub fn record_observation(
        &mut self,
        resource: &inventory_core::inventory::ResourceKey,
        observation: crate::evidence::fact::ObservationInput<'_>,
    ) -> Result<crate::evidence::fact::DedupOutcome, FindingLogError> {
        if observation.subject_key != resource.id.as_str().as_bytes() {
            return Err(FindingLogError::SubjectKeyMismatch);
        }
        self.logs
            .entry((resource.account.clone(), resource.region.clone()))
            .or_default()
            .record_observation(observation)
            .map_err(FindingLogError::Fact)
    }

    #[must_use]
    pub fn scope_count(&self) -> usize {
        self.logs.len()
    }

    pub fn finding_count(&self) -> usize {
        self.logs
            .values()
            .map(crate::evidence::fact::FindingLog::len)
            .sum()
    }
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
#[must_use]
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
    PartialCoverage,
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
    impl<T: Copy> Observed<T> {
        pub open spec fn is_partial_spec(self) -> bool {
            matches!(self, Observed::Partial)
        }

        pub open spec fn is_missing_spec(self) -> bool {
            matches!(self, Observed::Missing)
        }

        pub open spec fn known_spec(self) -> Option<T> {
            match self {
                Observed::Known(value) => Some(value),
                Observed::Missing | Observed::Partial => None,
            }
        }

        #[verifier::when_used_as_spec(is_partial_spec)]
        pub fn is_partial(self) -> bool {
            matches!(self, Self::Partial)
        }

        #[verifier::when_used_as_spec(is_missing_spec)]
        pub fn is_missing(self) -> bool {
            matches!(self, Self::Missing)
        }

        #[verifier::when_used_as_spec(known_spec)]
        pub fn known(self) -> Option<T> {
            match self {
                Self::Known(value) => Some(value),
                Self::Missing | Self::Partial => None,
            }
        }
    }

    pub open spec fn provider_is_empty_spec(subject: SubjectEvidence) -> bool {
        match (
            subject.active_instances,
            subject.service_references,
            subject.observation_window_days,
        ) {
            (Observed::Known(instances), Observed::Known(services), Observed::Known(days)) => {
                instances == 0 && services == 0 && days >= 30
            }
            _ => false,
        }
    }

    pub open spec fn provider_classification_spec(
        subject: SubjectEvidence,
    ) -> Classification {
        match (
            subject.scope_observed,
            subject.active_instances,
            subject.service_references,
            subject.observation_window_days,
            subject.scheduled_scaling,
            subject.standby,
        ) {
            (Observed::Partial, _, _, _, _, _)
            | (_, Observed::Partial, _, _, _, _)
            | (_, _, Observed::Partial, _, _, _)
            | (_, _, _, Observed::Partial, _, _)
            | (_, _, _, _, Observed::Partial, _)
            | (_, _, _, _, _, Observed::Partial) => {
                Classification::NotAssessed(NotAssessedReason::PartialCoverage)
            }
            (Observed::Missing, _, _, _, _, _)
            | (_, Observed::Missing, _, _, _, _)
            | (_, _, Observed::Missing, _, _, _)
            | (_, _, _, Observed::Missing, _, _)
            | (_, _, _, _, Observed::Missing, _)
            | (_, _, _, _, _, Observed::Missing) => {
                if matches!(subject.scope_observed, Observed::Missing) {
                    Classification::NotAssessed(NotAssessedReason::MissingScope)
                } else if matches!(subject.active_instances, Observed::Missing)
                    || matches!(subject.service_references, Observed::Missing)
                {
                    Classification::NotAssessed(NotAssessedReason::MissingTaskCount)
                } else if matches!(subject.observation_window_days, Observed::Missing) {
                    Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
                } else {
                    Classification::NotAssessed(NotAssessedReason::MissingExclusionStatus)
                }
            }
            (
                Observed::Known(true),
                Observed::Known(instances),
                Observed::Known(services),
                Observed::Known(days),
                Observed::Known(scheduled),
                Observed::Known(standby),
            ) => {
                if instances < 0 || services < 0 || days < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else if scheduled || standby {
                    Classification::NotEligible
                } else if provider_is_empty_spec(subject) {
                    Classification::Finding
                } else {
                    Classification::NotEligible
                }
            }
            (Observed::Known(false), _, _, _, _, _) => {
                Classification::NotAssessed(NotAssessedReason::MissingScope)
            }
        }
    }

    pub open spec fn ecr_classification_spec(subject: SubjectEvidence) -> Classification {
        match (
            subject.scope_observed,
            subject.unreferenced_bytes,
            subject.referenced,
        ) {
            (Observed::Partial, _, _) | (_, Observed::Partial, _) | (_, _, Observed::Partial) => {
                Classification::NotAssessed(NotAssessedReason::PartialCoverage)
            }
            (Observed::Missing, _, _) | (_, Observed::Missing, _) | (_, _, Observed::Missing) => {
                if matches!(subject.scope_observed, Observed::Missing) {
                    Classification::NotAssessed(NotAssessedReason::MissingScope)
                } else if matches!(subject.unreferenced_bytes, Observed::Missing) {
                    Classification::NotAssessed(NotAssessedReason::MissingUnreferencedBytes)
                } else {
                    Classification::NotAssessed(NotAssessedReason::MissingManifestReference)
                }
            }
            (Observed::Known(false), _, _) => {
                Classification::NotAssessed(NotAssessedReason::MissingScope)
            }
            (Observed::Known(true), Observed::Known(bytes), Observed::Known(referenced)) => {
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
    pub open spec fn observed_is_known<T: Copy>(observed: Observed<T>) -> bool {
        matches!(observed, Observed::Known(_))
    }

    #[verifier::when_used_as_spec(observed_is_known)]
    pub fn observed_known<T: Copy>(observed: Observed<T>) -> bool {
        matches!(observed, Observed::Known(_))
    }

    pub open spec fn observed_is_missing<T: Copy>(observed: Observed<T>) -> bool {
        matches!(observed, Observed::Missing)
    }

    pub open spec fn observed_is_partial<T: Copy>(observed: Observed<T>) -> bool {
        matches!(observed, Observed::Partial)
    }

    #[verifier::when_used_as_spec(observed_is_missing)]
    pub fn observed_missing<T: Copy>(observed: Observed<T>) -> bool {
        matches!(observed, Observed::Missing)
    }

    #[verifier::when_used_as_spec(observed_is_partial)]
    pub fn observed_partial<T: Copy>(observed: Observed<T>) -> bool {
        matches!(observed, Observed::Partial)
    }

    pub open spec fn classify_spec(
        check: CheckId,
        subject: SubjectEvidence,
    ) -> Classification {
        match (check, subject.kind) {
            (CheckId::EmptyEcsCapacityProvider, SubjectKind::EcsCapacityProvider) => {
                match (
                    subject.scope_observed,
                    subject.active_instances,
                    subject.service_references,
                    subject.observation_window_days,
                    subject.scheduled_scaling,
                    subject.standby,
                ) {
                    (Observed::Partial, _, _, _, _, _)
                    | (_, Observed::Partial, _, _, _, _)
                    | (_, _, Observed::Partial, _, _, _)
                    | (_, _, _, Observed::Partial, _, _)
                    | (_, _, _, _, Observed::Partial, _)
                    | (_, _, _, _, _, Observed::Partial) => {
                        Classification::NotAssessed(NotAssessedReason::PartialCoverage)
                    }
                    (Observed::Missing, _, _, _, _, _)
                    | (_, Observed::Missing, _, _, _, _)
                    | (_, _, Observed::Missing, _, _, _)
                    | (_, _, _, Observed::Missing, _, _)
                    | (_, _, _, _, Observed::Missing, _)
                    | (_, _, _, _, _, Observed::Missing) => {
                        if matches!(subject.scope_observed, Observed::Missing) {
                            Classification::NotAssessed(NotAssessedReason::MissingScope)
                        } else if matches!(subject.active_instances, Observed::Missing)
                            || matches!(subject.service_references, Observed::Missing)
                        {
                            Classification::NotAssessed(NotAssessedReason::MissingTaskCount)
                        } else if matches!(subject.observation_window_days, Observed::Missing) {
                            Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
                        } else {
                            Classification::NotAssessed(NotAssessedReason::MissingExclusionStatus)
                        }
                    }
                    (
                        Observed::Known(true),
                        Observed::Known(instances),
                        Observed::Known(services),
                        Observed::Known(days),
                        Observed::Known(scheduled),
                        Observed::Known(standby),
                    ) => {
                        #[cfg(inventory_verus)]
                        let provider_is_unused = instances == 0 && services == 0 && days >= 30;
                        #[cfg(not(inventory_verus))]
                        let provider_is_unused =
                            flux_core::provider_is_unused(instances, services, days);
                        if instances < 0 || services < 0 || days < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if scheduled || standby {
                            Classification::NotEligible
                        } else if provider_is_unused {
                            Classification::Finding
                        } else {
                            Classification::NotEligible
                        }
                    }
                    (Observed::Known(false), _, _, _, _, _) => {
                        Classification::NotAssessed(NotAssessedReason::MissingScope)
                    }
                }
            }
            (CheckId::UnreferencedEcrLayerBytes, SubjectKind::EcrRepository) => {
                match (
                    subject.scope_observed,
                    subject.unreferenced_bytes,
                    subject.referenced,
                ) {
                    (Observed::Partial, _, _)
                    | (_, Observed::Partial, _)
                    | (_, _, Observed::Partial) => {
                        Classification::NotAssessed(NotAssessedReason::PartialCoverage)
                    }
                    (Observed::Missing, _, _)
                    | (_, Observed::Missing, _)
                    | (_, _, Observed::Missing) => {
                        if matches!(subject.scope_observed, Observed::Missing) {
                            Classification::NotAssessed(NotAssessedReason::MissingScope)
                        } else if matches!(subject.unreferenced_bytes, Observed::Missing) {
                            Classification::NotAssessed(NotAssessedReason::MissingUnreferencedBytes)
                        } else {
                            Classification::NotAssessed(NotAssessedReason::MissingManifestReference)
                        }
                    }
                    (Observed::Known(false), _, _) => {
                        Classification::NotAssessed(NotAssessedReason::MissingScope)
                    }
                    (Observed::Known(true), Observed::Known(bytes), Observed::Known(referenced)) => {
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
            _ => Classification::NotEligible,
        }
    }
}

#[path = "wcontainers07/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[must_use]
pub fn classify(check: CheckId, subject: SubjectEvidence) -> Classification {
    match (check, subject.kind) {
        (CheckId::EmptyEcsCapacityProvider, SubjectKind::EcsCapacityProvider) => {
            let classification = match (
                subject.scope_observed,
                subject.active_instances,
                subject.service_references,
                subject.observation_window_days,
                subject.scheduled_scaling,
                subject.standby,
            ) {
                (Observed::Partial, _, _, _, _, _)
                | (_, Observed::Partial, _, _, _, _)
                | (_, _, Observed::Partial, _, _, _)
                | (_, _, _, Observed::Partial, _, _)
                | (_, _, _, _, Observed::Partial, _)
                | (_, _, _, _, _, Observed::Partial) => {
                    Classification::NotAssessed(NotAssessedReason::PartialCoverage)
                }
                (Observed::Missing, _, _, _, _, _)
                | (_, Observed::Missing, _, _, _, _)
                | (_, _, Observed::Missing, _, _, _)
                | (_, _, _, Observed::Missing, _, _)
                | (_, _, _, _, Observed::Missing, _)
                | (_, _, _, _, _, Observed::Missing) => {
                    if matches!(subject.scope_observed, Observed::Missing) {
                        Classification::NotAssessed(NotAssessedReason::MissingScope)
                    } else if matches!(subject.active_instances, Observed::Missing)
                        || matches!(subject.service_references, Observed::Missing)
                    {
                        Classification::NotAssessed(NotAssessedReason::MissingTaskCount)
                    } else if matches!(subject.observation_window_days, Observed::Missing) {
                        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
                    } else {
                        Classification::NotAssessed(NotAssessedReason::MissingExclusionStatus)
                    }
                }
                (
                    Observed::Known(true),
                    Observed::Known(instances),
                    Observed::Known(references),
                    Observed::Known(days),
                    Observed::Known(scheduled),
                    Observed::Known(standby),
                ) => {
                    #[cfg(inventory_verus)]
                    let provider_is_unused = instances == 0 && references == 0 && days >= 30;
                    #[cfg(not(inventory_verus))]
                    let provider_is_unused =
                        flux_core::provider_is_unused(instances, references, days);
                    if instances < 0 || references < 0 || days < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else if scheduled || standby {
                        Classification::NotEligible
                    } else if provider_is_unused {
                        Classification::Finding
                    } else {
                        Classification::NotEligible
                    }
                }
                (Observed::Known(false), _, _, _, _, _) => {
                    Classification::NotAssessed(NotAssessedReason::MissingScope)
                }
            };
            #[cfg(inventory_verus)]
            proof! {
                assert(classification == provider_classification_spec(subject)) by {
                    reveal(observed_is_missing);
                }
            }
            classification
        }
        (CheckId::UnreferencedEcrLayerBytes, SubjectKind::EcrRepository) => {
            let classification = match (
                subject.scope_observed,
                subject.unreferenced_bytes,
                subject.referenced,
            ) {
                (Observed::Partial, _, _)
                | (_, Observed::Partial, _)
                | (_, _, Observed::Partial) => {
                    Classification::NotAssessed(NotAssessedReason::PartialCoverage)
                }
                (Observed::Missing, _, _)
                | (_, Observed::Missing, _)
                | (_, _, Observed::Missing) => {
                    if matches!(subject.scope_observed, Observed::Missing) {
                        Classification::NotAssessed(NotAssessedReason::MissingScope)
                    } else if matches!(subject.unreferenced_bytes, Observed::Missing) {
                        Classification::NotAssessed(NotAssessedReason::MissingUnreferencedBytes)
                    } else {
                        Classification::NotAssessed(NotAssessedReason::MissingManifestReference)
                    }
                }
                (Observed::Known(false), _, _) => {
                    Classification::NotAssessed(NotAssessedReason::MissingScope)
                }
                (Observed::Known(true), Observed::Known(bytes), Observed::Known(referenced)) => {
                    #[cfg(inventory_verus)]
                    let layer_is_unreferenced = bytes > 0 && !referenced;
                    #[cfg(not(inventory_verus))]
                    let layer_is_unreferenced =
                        flux_core::ecr_layer_unreferenced(bytes, referenced);
                    if bytes < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else if layer_is_unreferenced {
                        Classification::Finding
                    } else {
                        Classification::NotEligible
                    }
                }
            };
            #[cfg(inventory_verus)]
            proof! {
                assert(classification == ecr_classification_spec(subject)) by {
                    reveal(observed_is_missing);
                }
            }
            classification
        }
        _ => Classification::NotEligible,
    }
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
