#[path = "commit/edges.rs"]
pub(super) mod edges;
mod references_tail;

pub(super) use references_tail::{edge_source, reference_path, reference_scope};

use super::{ChangeStats, CommitResult, WorkCommitResult};

impl ChangeStats {
    pub fn checked_add(self, other: Self) -> Option<Self> {
        Some(Self {
            resources_inserted: self
                .resources_inserted
                .checked_add(other.resources_inserted)?,
            resources_changed: self
                .resources_changed
                .checked_add(other.resources_changed)?,
            resources_deleted: self
                .resources_deleted
                .checked_add(other.resources_deleted)?,
            edges_changed: self.edges_changed.checked_add(other.edges_changed)?,
        })
    }
}

impl WorkCommitResult {
    pub fn total_stats(results: &[Self]) -> Option<ChangeStats> {
        results
            .iter()
            .try_fold(ChangeStats::default(), |total, result| {
                total.checked_add(match result {
                    Self::Page {
                        result: CommitResult { stats, .. },
                        ..
                    }
                    | Self::Finish(stats) => *stats,
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn empty_acknowledgements_have_zero_changes() {
        assert_eq!(
            WorkCommitResult::total_stats(&[]),
            Some(ChangeStats::default())
        );
    }

    proptest! {
        #[test]
        fn mixed_acknowledgements_check_each_counter(a in any::<[u64; 4]>(), b in any::<[u64; 4]>()) {
            let stats = |[resources_inserted, resources_changed, resources_deleted, edges_changed]: [u64; 4]| ChangeStats {
                resources_inserted, resources_changed, resources_deleted, edges_changed,
            };
            let results = [WorkCommitResult::Page {
                result: CommitResult { stats: stats(a), next_generation: None, repeated_token: true },
                kept: None,
            }, WorkCommitResult::Finish(stats(b))];
            let expected = a.into_iter().zip(b).map(|(x,y)| x.checked_add(y)).collect::<Option<Vec<_>>>()
                .and_then(|values| values.try_into().ok()).map(stats);
            prop_assert_eq!(WorkCommitResult::total_stats(&results), expected);
        }
    }
}
