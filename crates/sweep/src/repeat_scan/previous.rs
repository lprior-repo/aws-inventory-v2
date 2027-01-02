use crate::change_history::ParentRef;
use inventory_core::inventory::{ResourceKey, ScopeKey};
use inventory_engine::inventory::{CompletedSweep, SweepId};
use std::collections::{BTreeMap, BTreeSet};

pub const HISTORY_OVERLAP_MS: i64 = 3_600_000;
pub const MAX_AGE_MS: i64 = 86_400_000;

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
                | "GetFunctionConfiguration"
                | "GetPolicy",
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
                "AddPermission",
                "RemovePermission",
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
    pub fn history_covers_child_changes(service: &str, operation: &str) -> bool {
        !(service == "lambda" && operation == "ListProvisionedConcurrencyConfigs")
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
        ParentRef { kind: self.kind.clone(), id: self.id.clone() }
    }

    #[must_use]
    pub fn matches(&self, family: ChildFamily, event: &ParentRef) -> bool {
        self.match_event(family, event) == ParentMatch::Changed
    }

    #[must_use]
    pub fn match_event(&self, family: ChildFamily, event: &ParentRef) -> ParentMatch {
        let expected_kind = family.parent_kind();
        if self.kind != expected_kind || event.kind != expected_kind {
            return ParentMatch::Unchanged;
        }
        let Some(self_canonical) = canonical_parent(CanonicalParentSource {
            kind: &self.kind,
            id: &self.id,
            account: Some(&self.account),
            region: Some(&self.region),
        }) else {
            return ParentMatch::Unresolvable;
        };
        let Some(event_canonical) = canonical_parent(CanonicalParentSource {
            kind: &event.kind,
            id: &event.id,
            account: None,
            region: None,
        }) else {
            return ParentMatch::Unresolvable;
        };
        if self_canonical.name == event_canonical.name
            && (event_canonical.account.is_empty() || event_canonical.account == self_canonical.account)
            && (event_canonical.region.is_empty() || event_canonical.region == self_canonical.region)
        {
            ParentMatch::Changed
        } else {
            ParentMatch::Unchanged
        }
    }
}

#[derive(Clone, Debug)]
pub struct PreviousComplete {
    pub sweep_id: SweepId,
    pub watermark_ms: i64,
    pub authority_fingerprint: [u8; 32],
    pub observations: BTreeMap<ScopeKey, i64>,
    pub complete: bool,
}

impl PreviousComplete {
    #[must_use]
    pub fn from_snapshot(snapshot: CompletedSweep) -> Self {
        Self {
            sweep_id: snapshot.sweep_id,
            watermark_ms: snapshot.started_at_ms,
            authority_fingerprint: snapshot.authority_fingerprint,
            observations: snapshot.observations.into_iter().collect(),
            complete: true,
        }
    }

    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    #[must_use]
    pub fn is_fresh(&self, now_ms: i64) -> bool {
        self.watermark_ms > 0
            && now_ms >= self.watermark_ms
            && now_ms.saturating_sub(self.watermark_ms) <= MAX_AGE_MS
    }

    #[must_use]
    pub fn previous_observed_at_exact(&self, scope: &ScopeKey) -> Option<i64> {
        self.observations.get(scope).copied()
    }

    #[must_use]
    pub fn reusable_observed_at(&self, scope: &ScopeKey, now_ms: i64) -> Option<i64> {
        self.previous_observed_at_exact(scope)
            .filter(|observed_at_ms| (0..=MAX_AGE_MS).contains(&now_ms.saturating_sub(*observed_at_ms)))
    }

    #[must_use]
    pub fn compatible(&self, fingerprint: Option<[u8; 32]>) -> bool {
        self.watermark_ms > 0
            && self.min_observed_at() > 0
            && !self.observations.is_empty()
            && fingerprint == Some(self.authority_fingerprint)
    }

    #[must_use]
    pub fn min_observed_at(&self) -> i64 {
        self.observations.values().copied().min().unwrap_or(0)
    }

    #[must_use]
    pub fn window_since_ms(&self) -> i64 {
        self.watermark_ms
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParentMatch {
    Changed,
    Unchanged,
    Unresolvable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanonicalParent {
    pub kind: String,
    pub account: String,
    pub region: String,
    pub name: String,
}

#[must_use]
pub struct CanonicalParentSource<'a> {
    pub kind: &'a str,
    pub id: &'a str,
    pub account: Option<&'a str>,
    pub region: Option<&'a str>,
}

pub fn canonical_parent(
    CanonicalParentSource { kind, id, account, region }: CanonicalParentSource<'_>,
) -> Option<CanonicalParent> {
    let mut parts = id.splitn(6, ':');
    let mut account = account.map(str::to_owned);
    let mut region = region.map(str::to_owned);
    let name = if id.starts_with("arn:") {
        let _arn = parts.next()?;
        let _partition = parts.next()?;
        let _service = parts.next()?;
        region = parts.next().map(str::to_owned);
        account = parts.next().map(str::to_owned);
        let resource = parts.next()?;
        let name = resource.split(':').nth(1)?.to_owned();
        if name.is_empty() {
            return None;
        }
        name
    } else {
        if id.is_empty() {
            return None;
        }
        let name = if kind == "AWS::Lambda::Function" {
            id.split_once(':').map_or_else(|| id.to_owned(), |(head, _)| head.to_owned())
        } else {
            id.to_owned()
        };
        if name.is_empty() {
            return None;
        }
        name
    };
    Some(CanonicalParent {
        kind: kind.to_owned(),
        account: account.unwrap_or_default(),
        region: region.unwrap_or_default(),
        name,
    })
}

#[cfg(test)]
mod tests;
