mod binding;
#[cfg(test)]
mod binding_tests;
mod context_budget;
mod contexts;
mod eligibility;
mod enumeration;
mod work;
#[cfg(test)]
use binding::row_value;
pub(crate) use binding::{consumes_current, resolve_binding};
pub(super) use contexts::*;
pub(crate) use contexts::{FrameSources, project_frame};
#[cfg(test)]
use enumeration::{EnumerationRow, child_for_row};
pub(crate) use enumeration::{FieldInputs, FieldResolution, child_region, eligible, fields};
pub(super) use work::{ChildWorkContext, WorkBatch, reconcile_scopes, work_with_row_children};
#[cfg(test)]
mod lambda_tests;
#[cfg(test)]
pub(crate) mod policy_dfgk_tests;
#[cfg(test)]
mod scalar_tests;
pub(super) use context_budget::PageContextBudget;
#[cfg(test)]
pub(super) use context_budget::Rows;

use super::consumer_index::ConsumerIndex;
use crate::{SweepError, input, record};
use inventory_core::{
    catalog::runtime::{BindingSource, CallablePlan, ExecutionBranch, PlanPurpose, PlanScope},
    inventory::{
        AccountId, DiscoveryContext, DiscoveryFrame, DiscoveryFrameIdentity, OperationId, Region,
        RegionId, ResourceKey, ScopeKey, ServiceId,
    },
    record::{FieldId, Record, RecordRead, Value, ValueRef},
};
use inventory_engine::inventory::{SweepId, WorkSpec};

#[cfg(test)]
use inventory_core::inventory::Observation;

pub(crate) struct Context<'a, 'catalog> {
    consumers: &'a ConsumerIndex<'a, 'catalog>,
    parent_plan: &'a CallablePlan<'catalog>,
    listed_versions: bool,
    sweep: &'a SweepId,
    account: &'a AccountId,
    home: &'a RegionId,
}

impl<'a, 'catalog> Context<'a, 'catalog> {
    pub(crate) fn new(
        parent_plan: &'a CallablePlan<'catalog>,
        sweep: &'a SweepId,
        account: &'a AccountId,
        home: &'a RegionId,
        consumers: &'a ConsumerIndex<'a, 'catalog>,
    ) -> Self {
        Self {
            consumers,
            parent_plan,
            listed_versions: false,
            sweep,
            account,
            home,
        }
    }

    pub(super) fn with_listed_versions(mut self, listed: bool) -> Self {
        self.listed_versions = listed
            && self
                .consumers
                .stage_id("lambda", "ListVersionsByFunction", None)
                .is_some_and(|stage| {
                    self.consumers.downstream_count(stage) == 0
                        && self.consumers.consumers(stage).next().is_none()
                });
        self
    }
}

#[derive(Clone, Copy)]
pub(crate) struct BindingContext<'a, 'catalog> {
    pub parent_plan: &'a CallablePlan<'catalog>,
    pub account: Option<&'a AccountId>,
}

#[derive(Clone, Copy)]
pub(crate) struct BindingRow<'a> {
    pub row: &'a dyn RecordRead,
    pub region: &'a Region,
    pub branch: Option<&'a str>,
    pub ancestry: &'a DiscoveryContext,
}

pub(crate) struct RowContext<'a> {
    pub row: &'a dyn RecordRead,
    pub parent: Option<&'a ResourceKey>,
    pub scope: &'a ScopeKey,
    pub ancestry: &'a DiscoveryContext,
}

impl RowContext<'_> {
    fn bindings(&self) -> BindingRow<'_> {
        BindingRow {
            row: self.row,
            region: self.scope.region(),
            branch: self.scope.branch(),
            ancestry: self.ancestry,
        }
    }
}

impl<'catalog> Context<'_, 'catalog> {
    fn bindings(&self) -> BindingContext<'_, 'catalog> {
        BindingContext {
            parent_plan: self.parent_plan,
            account: Some(self.account),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn child_binding_reads_actual_parent_identity() -> Result<(), Box<dyn std::error::Error>> {
        let field = FieldId::new(7)?;
        let map = std::collections::BTreeMap::from([(
            inventory_core::record::Key::Field(field),
            Value::Text("vpc-actual".to_owned()),
        )]);
        let row = Record::encode(&Value::Map(map))?;
        assert_eq!(
            row_value(&row, &[field])?,
            (true, Some(Value::Text("vpc-actual".to_owned())))
        );
        Ok(())
    }

    #[test]
    fn child_scope_obeys_compiled_region_class() -> Result<(), Box<dyn std::error::Error>> {
        let home = RegionId::parse("us-east-1")?;
        assert_eq!(
            child_region(PlanScope::Account, &Region::Regional(home.clone()), &home),
            Region::Global
        );
        assert_eq!(
            child_region(PlanScope::HomeRegion, &Region::Global, &home),
            Region::Regional(home)
        );
        Ok(())
    }
}

#[cfg(test)]
mod policy_gk_children_tests;
#[cfg(test)]
mod policy_lp_completion_tests;
#[cfg(test)]
mod policy_qs_tests;
#[cfg(test)]
mod policy_tz_completion_tests;
#[cfg(test)]
mod vpc_enforcement_tests;
