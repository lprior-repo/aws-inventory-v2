use super::{
    EntryError, GraphError, PendingProjection, ProjectionError, ProjectionIdentity,
    ProjectionReport, ResourceKey,
};

pub(super) enum Step {
    InspectHead,
    MarkRebuild,
    Idle,
    Claim,
    Drain,
    Rebuild(PendingProjection, Vec<PendingProjection>),
    Deliver(Vec<PendingProjection>, Option<u64>),
    Refresh(Outcome, bool),
}

pub(super) enum Outcome {
    Complete,
    Incomplete,
    Applied { acknowledged: u64, offline: bool },
}

impl Outcome {
    pub(super) fn report(self, pending: u64) -> ProjectionReport {
        let (acknowledged, offline) = match self {
            Self::Applied {
                acknowledged,
                offline,
            } => (acknowledged, offline),
            Self::Complete | Self::Incomplete => (0, false),
        };
        ProjectionReport {
            acknowledged,
            pending,
            offline,
            rebuild_incomplete: matches!(self, Self::Incomplete),
        }
    }
}

impl Step {
    pub(super) fn start(
        pending: u64,
        stored: Option<&ProjectionIdentity>,
        target: Option<(&str, &str)>,
    ) -> Self {
        let changed = stored
            .zip(target)
            .is_some_and(|(id, (endpoint, graph))| id.differs(endpoint, graph));
        match (changed, pending) {
            (true, 0) => Self::MarkRebuild,
            (true, _) => Self::InspectHead,
            (false, 0) => Self::Idle,
            (false, _) => Self::Claim,
        }
    }

    pub(super) fn head(entries: &[PendingProjection]) -> Self {
        if entries.first().is_some_and(|entry| entry.full_rebuild) {
            Self::Claim
        } else {
            Self::MarkRebuild
        }
    }

    pub(super) fn claimed(result: Result<(), GraphError>) -> Result<Self, ProjectionError> {
        match result {
            Ok(()) => Ok(Self::Drain),
            Err(error) => Self::delivered(None, 0, Err(error.into())),
        }
    }

    pub(super) fn batch(entries: Vec<PendingProjection>) -> Self {
        match entries.iter().find(|entry| entry.full_rebuild) {
            Some(marker) => Self::Rebuild(marker.clone(), entries),
            None if entries.is_empty() => Self::Refresh(Outcome::Complete, false),
            None => Self::Deliver(entries, None),
        }
    }

    pub(super) fn rebuilt(
        entries: Vec<PendingProjection>,
        result: Result<Option<u64>, EntryError>,
    ) -> Result<Self, ProjectionError> {
        match result {
            Ok(Some(count)) => Ok(Self::Deliver(entries, Some(count))),
            Ok(None) => Ok(Self::Refresh(Outcome::Incomplete, false)),
            Err(error) => Self::delivered(None, 0, Err(error)),
        }
    }

    pub(super) fn delivered(
        rebuilt: Option<u64>,
        applied: u64,
        result: Result<(), EntryError>,
    ) -> Result<Self, ProjectionError> {
        let offline = match result {
            Ok(()) => false,
            Err(EntryError::Offline) => true,
            Err(EntryError::Projection(error)) => return Err(error),
            Err(EntryError::Store(error)) => return Err(error.into()),
        };
        let acknowledged = rebuilt.unwrap_or_default().saturating_add(applied);
        Ok(Self::Refresh(
            Outcome::Applied {
                acknowledged,
                offline,
            },
            rebuilt.is_none() && applied > 0,
        ))
    }
}

pub(super) fn isolated_keys(
    entries: &[PendingProjection],
) -> Result<Option<Vec<&ResourceKey>>, ProjectionError> {
    if entries.len() < 2
        || entries
            .iter()
            .any(|e| e.deleted || e.full_rebuild || e.revision < 1)
    {
        return Ok(None);
    }
    entries
        .iter()
        .map(|entry| {
            entry
                .key
                .as_ref()
                .ok_or(ProjectionError::InvalidConfiguration)
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn entry(revision: i64, full_rebuild: bool) -> PendingProjection {
        PendingProjection {
            key: None,
            revision,
            deleted: false,
            full_rebuild,
        }
    }

    #[test]
    fn changed_destination_requires_a_leading_marker() {
        let old = ProjectionIdentity {
            endpoint: "a".into(),
            graph: "g".into(),
        };
        let start = |n| Step::start(n, Some(&old), Some(("b", "g")));
        assert!(matches!(start(0), Step::MarkRebuild));
        assert!(matches!(start(1), Step::InspectHead));
        assert!(matches!(Step::head(&[]), Step::MarkRebuild));
        assert!(matches!(
            Step::head(&[entry(1, false), entry(2, true)]),
            Step::MarkRebuild
        ));
        assert!(matches!(Step::head(&[entry(2, true)]), Step::Claim));
    }

    #[test]
    fn first_marker_precedes_deltas_and_incomplete_rebuild_stops_delivery() {
        let entries = vec![entry(1, false), entry(2, true), entry(3, true)];
        assert!(
            matches!(Step::batch(entries.clone()), Step::Rebuild(marker, batch) if marker.revision == 2 && batch == entries)
        );
        assert!(matches!(
            Step::rebuilt(entries, Ok(None)),
            Ok(Step::Refresh(Outcome::Incomplete, false))
        ));
        assert!(matches!(
            Step::claimed(Err(GraphError::OwnershipLost)),
            Err(ProjectionError::OwnershipLost)
        ));
    }

    #[test]
    fn acknowledged_count_saturates_after_rebuild() {
        assert!(matches!(
            Step::delivered(Some(u64::MAX), 1, Ok(())),
            Ok(Step::Refresh(
                Outcome::Applied {
                    acknowledged: u64::MAX,
                    offline: false
                },
                false
            ))
        ));
    }

    proptest! {
        #[test]
        fn refresh_preserves_pending_and_counts_only_committed_work(
            rebuilt in proptest::option::of(any::<u64>()), applied in any::<u64>(),
            pending in any::<u64>(), offline in any::<bool>()
        ) {
            let result = if offline { Err(EntryError::Offline) } else { Ok(()) };
            let actual = match Step::delivered(rebuilt, applied, result) {
                Ok(Step::Refresh(outcome, persist)) => Some((outcome.report(pending), persist)),
                Ok(Step::InspectHead)
                | Ok(Step::MarkRebuild)
                | Ok(Step::Idle)
                | Ok(Step::Claim)
                | Ok(Step::Drain)
                | Ok(Step::Rebuild(..))
                | Ok(Step::Deliver(..))
                | Err(_) => None,
            };
            let expected = ProjectionReport {
                acknowledged: u64::try_from(
                    u128::from(applied).saturating_add(u128::from(rebuilt.unwrap_or_default()))
                ).unwrap_or(u64::MAX),
                pending, offline, rebuild_incomplete: false,
            };
            prop_assert_eq!(actual, Some((expected, rebuilt.is_none() && applied != 0)));
        }
    }
}
