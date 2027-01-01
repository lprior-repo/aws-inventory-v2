use super::{ExecutionBranch, PlanScope};
use std::collections::TryReserveError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlanId(pub(super) u32);

impl PlanId {
    #[must_use]
    pub const fn ordinal(self) -> u32 {
        self.0
    }

    pub(super) fn new(value: usize) -> Result<Self, ExecutionIndexError> {
        u32::try_from(value)
            .map(Self)
            .map_err(|_| ExecutionIndexError::Bounds("plan identifier"))
    }

    pub(super) fn index(self) -> Option<usize> {
        let Ok(index) = usize::try_from(self.0) else {
            return None;
        };
        Some(index)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StageId(pub(super) u32);

impl StageId {
    #[must_use]
    pub const fn ordinal(self) -> u32 {
        self.0
    }

    pub(super) fn new(value: usize) -> Result<Self, ExecutionIndexError> {
        u32::try_from(value)
            .map(Self)
            .map_err(|_| ExecutionIndexError::Bounds("stage identifier"))
    }

    pub(super) fn index(self) -> Option<usize> {
        let Ok(index) = usize::try_from(self.0) else {
            return None;
        };
        Some(index)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExecutionIndexLimits {
    pub max_plans: usize,
    pub max_stages: usize,
    pub max_dependency_edges: usize,
    pub max_consumer_links: usize,
}

impl Default for ExecutionIndexLimits {
    fn default() -> Self {
        Self {
            max_plans: 65_536,
            max_stages: 262_144,
            max_dependency_edges: 4_194_304,
            max_consumer_links: 4_194_304,
        }
    }
}

impl ExecutionIndexLimits {
    pub(super) fn validate(self) -> Result<Self, ExecutionIndexError> {
        if !(1..=65_536).contains(&self.max_plans)
            || !(1..=1_048_576).contains(&self.max_stages)
            || self.max_dependency_edges > 16_777_216
            || self.max_consumer_links > 16_777_216
        {
            return Err(ExecutionIndexError::InvalidLimits);
        }
        Ok(self)
    }
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ExecutionIndexError {
    #[error("execution index limits are outside their supported bounds")]
    InvalidLimits,
    #[error("execution index exceeds the configured {0} bound")]
    Bounds(&'static str),
    #[error("execution index allocation failed")]
    Allocation(#[from] TryReserveError),
    #[error("execution index contains an unresolved producer")]
    MissingProducer,
    #[error("execution index contains a dependency cycle")]
    Cycle,
    #[error("execution index dependency depth exceeds u16")]
    Depth,
    #[error("execution index contains more than one {0} bootstrap plan")]
    DuplicateBootstrap(&'static str),
    #[error("execution index binding transform exceeds the catalog depth bound")]
    SourceDepth,
    #[error("execution index invariant failed")]
    Inconsistent,
}

#[derive(Clone, Copy, Debug)]
pub struct ExecutionStage<'a> {
    pub(super) id: StageId,
    pub(super) plan: PlanId,
    pub(super) branch: Option<&'a ExecutionBranch>,
    pub(super) scope: PlanScope,
    pub(super) depth: u16,
    pub(super) dependent: bool,
}

impl<'a> ExecutionStage<'a> {
    #[must_use]
    pub const fn id(&self) -> StageId {
        self.id
    }

    #[must_use]
    pub const fn plan_id(&self) -> PlanId {
        self.plan
    }

    #[must_use]
    pub const fn branch(&self) -> Option<&'a ExecutionBranch> {
        self.branch
    }

    #[must_use]
    pub const fn scope(&self) -> PlanScope {
        self.scope
    }

    #[must_use]
    pub const fn depth(&self) -> u16 {
        self.depth
    }

    #[must_use]
    pub const fn requires_parent(&self) -> bool {
        self.dependent
    }
}

#[derive(Debug, Default)]
pub struct BootstrapPlans {
    pub account_identity: Option<PlanId>,
    pub region_discovery: Option<PlanId>,
    pub endpoint_discovery: Vec<PlanId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExecutionIndexStats {
    pub plans: usize,
    pub stages: usize,
    pub roots: usize,
    pub dependency_edges: usize,
    pub consumer_links: usize,
    pub wildcard_consumers: usize,
}
