use crate::change_history::ParentRef;
use inventory_core::inventory::{ResourceKey, ScopeKey};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
            ]),
            Self::Sfn => BTreeSet::from([
                "CreateStateMachine",
                "UpdateStateMachine",
                "DeleteStateMachine",
                "PublishStateMachineVersion",
                "CreateStateMachineVersion",
                "CreateStateMachineAlias",
                "UpdateStateMachineAlias",
                "DeleteStateMachineAlias",
            ]),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParentIdentity {
    pub kind: String,
    pub id: String,
}

impl ParentIdentity {
    #[must_use]
    pub fn from_resource_key(key: &ResourceKey) -> Self {
        Self {
            kind: key.kind.as_str().to_owned(),
            id: key.id.as_str().to_owned(),
        }
    }

    #[must_use]
    pub fn as_parent_ref(&self) -> ParentRef {
        ParentRef {
            kind: self.kind.clone(),
            id: self.id.clone(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PreviousComplete {
    pub watermark_ms: i64,
    pub observations: BTreeMap<ScopeKey, i64>,
}

impl PreviousComplete {
    #[must_use]
    pub fn from_rows(rows: Vec<(ScopeKey, i64)>) -> Self {
        let mut observations = BTreeMap::new();
        let mut watermark_ms = 0_i64;
        for (scope, observed_at_ms) in rows {
            watermark_ms = watermark_ms.max(observed_at_ms);
            observations.insert(scope, observed_at_ms);
        }
        Self {
            watermark_ms,
            observations,
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.watermark_ms <= 0 && self.observations.is_empty()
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
