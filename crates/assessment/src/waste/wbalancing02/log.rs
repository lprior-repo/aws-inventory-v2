use crate::evidence::fact::Finding;
use inventory_core::inventory::ResourceKey;

#[derive(Clone, Debug, Default)]
pub struct BalancingLog {
    pub(super) entries: Vec<Finding>,
    pub(super) retired: Vec<Finding>,
    pub(super) entry_resources: Vec<ResourceKey>,
    pub(super) retired_resources: Vec<ResourceKey>,
}

impl BalancingLog {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn entries(&self) -> &[Finding] {
        &self.entries
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn active_position(
        &self,
        finding: &Finding,
        resource: &ResourceKey,
    ) -> Option<usize> {
        Self::position_in(&self.entries, &self.entry_resources, finding, resource)
    }

    pub(super) fn retired_position(
        &self,
        finding: &Finding,
        resource: &ResourceKey,
    ) -> Option<usize> {
        Self::position_in(&self.retired, &self.retired_resources, finding, resource)
    }

    fn position_in(
        entries: &[Finding],
        resources: &[ResourceKey],
        finding: &Finding,
        resource: &ResourceKey,
    ) -> Option<usize> {
        entries
            .iter()
            .zip(resources)
            .position(|(existing, existing_resource)| {
                existing_resource == resource
                    && existing.observation_key() == finding.observation_key()
                    && existing.rule_id() == finding.rule_id()
                    && existing.rule_version() == finding.rule_version()
                    && existing.subject_key() == finding.subject_key()
                    && existing.period() == finding.period()
            })
    }
}
