use crate::change_history::ParentRef;
use inventory_core::inventory::{ResourceKey, ScopeKey};
use inventory_engine::inventory::{CompletedSweep, SweepId};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChildFamily {
    Lambda,
    Sfn,
}

impl ChildFamily {
    #[must_use]
    pub fn for_scope(service: &str, operation: &str) -> Option<Self> {
        match (service, operation) {
            (
                "lambda",
                "ListAliases"
                | "ListVersionsByFunction"
                | "ListFunctionUrlConfigs"
                | "ListFunctionEventInvokeConfigs"
                | "ListProvisionedConcurrencyConfigs"
                | "GetFunctionConfiguration",
            ) => Some(Self::Lambda),
            (
                "sfn",
                "ListStateMachineVersions" | "ListStateMachineAliases" | "DescribeStateMachineAlias",
            ) => Some(Self::Sfn),
            _ => None,
        }
    }

    #[must_use]
    pub fn is_child_scope(scope: &ScopeKey) -> bool {
        scope.parent().is_some()
            && Self::for_scope(scope.service().as_str(), scope.operation().as_str()).is_some()
    }

    #[must_use]
    pub fn known_event_names(self) -> BTreeSet<&'static str> {
        match self {
            Self::Lambda => BTreeSet::from([
                "CreateFunction",
                "UpdateFunctionCode",
                "UpdateFunctionConfiguration",
                "DeleteFunction",
                "CreateAlias",
                "UpdateAlias",
                "DeleteAlias",
                "CreateFunctionUrlConfig",
                "UpdateFunctionUrlConfig",
                "DeleteFunctionUrlConfig",
                "PutFunctionEventInvokeConfig",
                "DeleteFunctionEventInvokeConfig",
                "CreateFunctionEventInvokeConfig",
                "UpdateFunctionEventInvokeConfig",
                "PutProvisionedConcurrencyConfig",
                "DeleteProvisionedConcurrencyConfig",
                "TagResource",
                "UntagResource",
            ]),
            Self::Sfn => BTreeSet::from([
                "CreateStateMachine",
                "UpdateStateMachine",
                "DeleteStateMachine",
                "PublishStateMachineVersion",
                "PublishVersion",
                "CreateStateMachineVersion",
                "CreateStateMachineAlias",
                "UpdateStateMachineAlias",
                "DeleteStateMachineAlias",
                "TagResource",
                "UntagResource",
            ]),
        }
    }

    #[must_use]
    pub fn event_source(self) -> &'static str {
        match self {
            Self::Lambda => "lambda.amazonaws.com",
            Self::Sfn => "states.amazonaws.com",
        }
    }

    #[must_use]
    pub fn parent_kind(self) -> &'static str {
        match self {
            Self::Lambda => "AWS::Lambda::Function",
            Self::Sfn => "AWS::StepFunctions::StateMachine",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParentIdentity {
    pub kind: String,
    pub id: String,
    account: String,
    region: String,
}

impl ParentIdentity {
    #[must_use]
    pub fn from_resource_key(key: &ResourceKey) -> Self {
        Self {
            kind: key.kind.as_str().to_owned(),
            id: key.id.as_str().to_owned(),
            account: key.account.as_str().to_owned(),
            region: key.region.as_str().to_owned(),
        }
    }

    #[must_use]
    pub fn as_parent_ref(&self) -> ParentRef {
        ParentRef {
            kind: self.kind.clone(),
            id: self.id.clone(),
        }
    }

    #[must_use]
    pub fn matches(&self, family: ChildFamily, event: &ParentRef) -> bool {
        let expected_kind = family.parent_kind();
        if self.kind != expected_kind || event.kind != expected_kind {
            return false;
        }
        if self.id == event.id {
            return true;
        }
        let (service, resource) = match family {
            ChildFamily::Lambda => ("lambda", "function"),
            ChildFamily::Sfn => ("states", "stateMachine"),
        };
        let partition = self
            .id
            .strip_prefix("arn:")
            .and_then(|arn| arn.split(':').next())
            .unwrap_or("aws");
        let expected = format!(
            "arn:{partition}:{service}:{}:{}:{resource}:{}",
            self.region, self.account, event.id
        );
        self.id == expected
    }
}

#[derive(Clone, Debug)]
pub struct PreviousComplete {
    pub sweep_id: SweepId,
    pub watermark_ms: i64,
    pub authority_fingerprint: [u8; 32],
    pub observations: BTreeMap<ScopeKey, i64>,
}

impl PreviousComplete {
    #[must_use]
    pub fn from_snapshot(snapshot: CompletedSweep) -> Self {
        Self {
            sweep_id: snapshot.sweep_id,
            watermark_ms: snapshot.started_at_ms,
            authority_fingerprint: snapshot.authority_fingerprint,
            observations: snapshot.observations.into_iter().collect(),
        }
    }

    #[must_use]
    pub fn compatible(&self, fingerprint: Option<[u8; 32]>) -> bool {
        self.watermark_ms > 0
            && !self.observations.is_empty()
            && fingerprint == Some(self.authority_fingerprint)
    }

    #[must_use]
    pub fn previous_observed_at(&self, scope: &ScopeKey) -> Option<i64> {
        self.observations.get(scope).copied()
    }

    #[must_use]
    pub fn is_new(&self, scope: &ScopeKey) -> bool {
        !self.observations.contains_key(scope)
    }
}

#[cfg(test)]
mod tests;
