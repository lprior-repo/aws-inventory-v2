use super::plan::{
    self, Key, Listing, Outcome, OwnedScopeTuple, Refusal, StoredRecord, StoredRow, StoredScope,
    StoredTag,
};
use inventory_assessment::snapshot::s08::{Admission, PublishError};
use inventory_core::inventory::ScopeOutcome;
use inventory_read::{
    model::{PageCursor, ResourceRow, ResourceRowSlice},
    pg::{RecordRef, RecordVisitError, ScopeOutcomePage, StoredScopeOutcome},
};
use std::{collections::BTreeMap, io::ErrorKind, num::TryFromIntError, time::Duration};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct PublishResolution {
    pub outcome: Outcome,
    pub warning: Option<String>,
}

pub(super) fn publish_outcome(
    result: Result<Admission<Refusal>, PublishError>,
    admitted: bool,
    name: String,
) -> Result<PublishResolution, PublishError> {
    match result {
        Ok(Admission::Publish) => Ok(PublishResolution {
            outcome: Outcome::Published(name),
            warning: None,
        }),
        Ok(Admission::Unchanged) => Ok(PublishResolution {
            outcome: Outcome::Unchanged,
            warning: None,
        }),
        Ok(Admission::Refuse(refusal)) => Ok(PublishResolution {
            outcome: Outcome::Refused(refusal),
            warning: None,
        }),
        Err(PublishError::Invalid(_)) => Ok(PublishResolution {
            outcome: Outcome::Refused(Refusal::Invalid),
            warning: None,
        }),
        Err(PublishError::BeforeRename(error))
            if !admitted && error.kind() == ErrorKind::WouldBlock =>
        {
            Ok(PublishResolution {
                outcome: Outcome::Busy,
                warning: None,
            })
        }
        Err(PublishError::ReleaseFailed(error)) => Ok(PublishResolution {
            warning: Some(format!(
                "aws-inventory: {name} is durable but unlocking the directory failed: {error}"
            )),
            outcome: Outcome::Published(name),
        }),
        Err(error) => Err(error),
    }
}

pub(super) fn duration_to_ms(elapsed: Duration) -> Result<i64, TryFromIntError> {
    i64::try_from(elapsed.as_millis())
}

pub(super) fn sum_file_bytes(lengths: impl IntoIterator<Item = u64>) -> Option<u64> {
    lengths
        .into_iter()
        .try_fold(0_u64, |total, len| total.checked_add(len))
}

pub(super) fn build_listing(
    file_lengths: &[u64],
    latest_finished_ms: Option<i64>,
) -> Option<Listing> {
    Some(Listing {
        files: file_lengths.len(),
        bytes: sum_file_bytes(file_lengths.iter().copied())?,
        latest_finished_ms,
    })
}

pub(super) fn latest_snapshot_ids<T>(
    snapshots: impl DoubleEndedIterator<Item = (T, i64)>,
) -> (Option<i64>, Vec<T>) {
    let mut reversed = snapshots.rev();
    let Some((first_id, latest_ms)) = reversed.next() else {
        return (None, Vec::new());
    };
    let mut ids = vec![first_id];
    for (id, created_at_ms) in reversed {
        if created_at_ms != latest_ms {
            break;
        }
        ids.push(id);
    }
    (Some(latest_ms), ids)
}

pub(super) fn record_visit_outcome<T, E: std::fmt::Debug>(
    visited: Result<T, RecordVisitError<E>>,
) -> Result<Result<(), Refusal>, RecordVisitError<E>> {
    match visited {
        Ok(_) => Ok(Ok(())),
        Err(RecordVisitError::Limit(_)) => Ok(Err(Refusal::Bounds)),
        Err(error) => Err(error),
    }
}

pub(super) fn key(account: &str, region: &str, kind: &str, id: &str) -> Key {
    Key {
        account: account.to_owned(),
        region: region.to_owned(),
        kind: kind.to_owned(),
        id: id.to_owned(),
    }
}

pub(super) fn stored_record(record: &RecordRef<'_>) -> StoredRecord {
    StoredRecord {
        key: key(record.account, record.region, record.kind, record.id),
        record: record.record.to_vec(),
    }
}

pub(super) fn stored_row(row: ResourceRow) -> StoredRow {
    StoredRow {
        key: key(
            row.key.account.as_str(),
            row.key.region.as_str(),
            row.key.kind.as_str(),
            row.key.id.as_str(),
        ),
        first_seen_ms: row.first_seen_ms,
        last_changed_ms: row.last_changed_ms,
        tags: row
            .tags
            .into_iter()
            .map(|tag| (tag.key, tag.value))
            .collect(),
        tag: row.tag_observation.map(|tag| StoredTag {
            coverage: tag.coverage,
            observed_at_ms: tag.observed_at_ms,
            last_complete_at_ms: tag.last_complete_at_ms,
            producer: inventory_core::inventory::TagSource::Inline,
        }),
    }
}

pub(super) fn stored_scope(scope: StoredScopeOutcome) -> StoredScope {
    StoredScope {
        account: scope.account.as_str().to_owned(),
        region: scope.region.as_str().to_owned(),
        service: scope.service.as_str().to_owned(),
        operation: scope.operation.as_str().to_owned(),
        outcome: scope.outcome,
    }
}

#[derive(Debug)]
pub(super) struct RowAccumulator {
    max_resources: usize,
    rows: Vec<StoredRow>,
    rows_truncated: bool,
}

impl RowAccumulator {
    pub(super) fn new(max_resources: usize) -> Self {
        Self {
            max_resources,
            rows: Vec::new(),
            rows_truncated: false,
        }
    }

    pub(super) fn push_page(&mut self, page: ResourceRowSlice) -> Option<PageCursor> {
        self.rows_truncated |= page.rows.iter().any(|row| row.tags_truncated);
        self.rows.extend(page.rows.into_iter().map(stored_row));
        match page.next {
            Some(next) if self.rows.len() <= self.max_resources && !self.rows_truncated => {
                Some(next)
            }
            _ => None,
        }
    }

    pub(super) fn into_parts(self) -> (Vec<StoredRow>, bool) {
        (self.rows, self.rows_truncated)
    }
}

#[derive(Debug, Default)]
pub(super) struct ScopeAccumulator {
    folded: BTreeMap<OwnedScopeTuple, ScopeOutcome>,
}

impl ScopeAccumulator {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(super) fn push_page(
        &mut self,
        page: ScopeOutcomePage,
    ) -> Result<Option<Box<[u8]>>, Refusal> {
        for scope in page.rows {
            plan::fold_scope(&mut self.folded, stored_scope(scope))?;
        }
        Ok(page.next)
    }

    pub(super) fn into_scopes(self) -> Vec<StoredScope> {
        plan::folded_scopes(self.folded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_assessment::snapshot::{s02::MAX_SWEEP_COVERAGE, s07::FrameValidationError};
    use inventory_core::{
        inventory::{
            AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ServiceId, TagCoverage,
        },
        record::ContentHash,
    };
    use inventory_read::{
        StoreError,
        model::{ResourceTag, StoredTagObservation},
        pg::RecordVisitLimit,
    };
    use std::{convert::Infallible, io};

    fn cursor(id: &str) -> PageCursor {
        PageCursor {
            account: "111111111111".to_owned(),
            region: "us-east-1".to_owned(),
            kind: "AWS::EC2::Instance".to_owned(),
            id: id.to_owned(),
        }
    }

    fn resource_row(
        id: &str,
        tags_truncated: bool,
        with_tags: bool,
    ) -> Result<ResourceRow, Box<dyn std::error::Error>> {
        Ok(ResourceRow {
            key: ResourceKey {
                account: AccountId::parse("111111111111")?,
                region: Region::parse("us-east-1")?,
                kind: Kind::parse("AWS::EC2::Instance")?,
                id: ResourceId::parse(id)?,
            },
            name: Some(format!("name-{id}")),
            content_hash: ContentHash::from_bytes([3_u8; 32]),
            record_bytes: 64,
            first_seen_ms: 100,
            last_changed_ms: 200,
            tags: if with_tags {
                vec![ResourceTag {
                    key: "env".to_owned(),
                    value: "prod".to_owned(),
                }]
            } else {
                Vec::new()
            },
            tags_truncated,
            tag_observation: if with_tags {
                Some(StoredTagObservation {
                    coverage: TagCoverage::Complete,
                    observed_at_ms: 300,
                    last_complete_at_ms: Some(250),
                    sweep_id: "sweep-1".to_owned(),
                    scope_key: Some(vec![1, 2, 3]),
                })
            } else {
                None
            },
        })
    }

    fn scope_outcome(
        region: &str,
        operation: &str,
        outcome: ScopeOutcome,
        has_parent: bool,
    ) -> Result<StoredScopeOutcome, Box<dyn std::error::Error>> {
        Ok(StoredScopeOutcome {
            scope_key: vec![0_u8].into_boxed_slice(),
            account: AccountId::parse("111111111111")?,
            region: Region::parse(region)?,
            service: ServiceId::parse("ec2")?,
            operation: OperationId::parse(operation)?,
            has_parent,
            outcome,
        })
    }

    #[test]
    fn publish_outcome_maps_ok_and_handled_error_variants() -> anyhow::Result<()> {
        let published = publish_outcome(Ok(Admission::Publish), true, "0001.snap".to_owned())?;
        anyhow::ensure!(
            published
                == PublishResolution {
                    outcome: Outcome::Published("0001.snap".to_owned()),
                    warning: None,
                }
        );

        let unchanged = publish_outcome(Ok(Admission::Unchanged), true, "0001.snap".to_owned())?;
        anyhow::ensure!(
            unchanged
                == PublishResolution {
                    outcome: Outcome::Unchanged,
                    warning: None,
                }
        );

        let refused = publish_outcome(
            Ok(Admission::Refuse(Refusal::Stale)),
            true,
            "0001.snap".to_owned(),
        )?;
        anyhow::ensure!(
            refused
                == PublishResolution {
                    outcome: Outcome::Refused(Refusal::Stale),
                    warning: None,
                }
        );

        let invalid = publish_outcome(
            Err(PublishError::Invalid(FrameValidationError::InvalidPayload)),
            false,
            "0001.snap".to_owned(),
        )?;
        anyhow::ensure!(
            invalid
                == PublishResolution {
                    outcome: Outcome::Refused(Refusal::Invalid),
                    warning: None,
                }
        );

        let busy = publish_outcome(
            Err(PublishError::BeforeRename(io::Error::new(
                ErrorKind::WouldBlock,
                "already locked",
            ))),
            false,
            "0001.snap".to_owned(),
        )?;
        anyhow::ensure!(
            busy == PublishResolution {
                outcome: Outcome::Busy,
                warning: None,
            }
        );

        let release_failed = publish_outcome(
            Err(PublishError::ReleaseFailed(io::Error::other(
                "unlock failed",
            ))),
            true,
            "0001.snap".to_owned(),
        )?;
        anyhow::ensure!(
            release_failed
                == PublishResolution {
                    outcome: Outcome::Published("0001.snap".to_owned()),
                    warning: Some(
                        "aws-inventory: 0001.snap is durable but unlocking the directory failed: unlock failed"
                            .to_owned()
                    ),
                }
        );

        Ok(())
    }

    #[test]
    fn publish_outcome_propagates_unhandled_errors() {
        assert!(matches!(
            publish_outcome(
                Err(PublishError::BeforeRename(io::Error::new(
                    ErrorKind::WouldBlock,
                    "locked after admit",
                ))),
                true,
                "0001.snap".to_owned(),
            ),
            Err(PublishError::BeforeRename(error)) if error.kind() == ErrorKind::WouldBlock
        ));

        assert!(matches!(
            publish_outcome(
                Err(PublishError::BeforeRename(io::Error::new(
                    ErrorKind::PermissionDenied,
                    "denied",
                ))),
                false,
                "0001.snap".to_owned(),
            ),
            Err(PublishError::BeforeRename(error)) if error.kind() == ErrorKind::PermissionDenied
        ));

        assert!(matches!(
            publish_outcome(
                Err(PublishError::DurabilityUnknown(io::Error::other(
                    "sync failed",
                ))),
                true,
                "0001.snap".to_owned(),
            ),
            Err(PublishError::DurabilityUnknown(_))
        ));
    }

    #[test]
    fn duration_to_ms_converts_and_checks_overflow() {
        assert_eq!(duration_to_ms(Duration::ZERO), Ok(0));
        assert_eq!(duration_to_ms(Duration::from_millis(42_500)), Ok(42_500));
        assert_eq!(duration_to_ms(Duration::new(1, 999_999)), Ok(1_000));
        assert_eq!(
            duration_to_ms(Duration::from_millis(9_223_372_036_854_775_807)),
            Ok(i64::MAX)
        );
        assert!(duration_to_ms(Duration::from_millis(9_223_372_036_854_775_808)).is_err());
        assert!(duration_to_ms(Duration::MAX).is_err());
    }

    #[test]
    fn sum_file_bytes_and_build_listing_check_overflow() {
        assert_eq!(sum_file_bytes([]), Some(0));
        assert_eq!(sum_file_bytes([10, 20, 30]), Some(60));
        assert_eq!(sum_file_bytes([u64::MAX, 0]), Some(u64::MAX));
        assert_eq!(sum_file_bytes([u64::MAX, 1]), None);
        assert_eq!(sum_file_bytes([u64::MAX.saturating_sub(5), 3, 3]), None);

        assert_eq!(
            build_listing(&[], None),
            Some(Listing {
                files: 0,
                bytes: 0,
                latest_finished_ms: None,
            })
        );
        assert_eq!(
            build_listing(&[128, 256], Some(5_000)),
            Some(Listing {
                files: 2,
                bytes: 384,
                latest_finished_ms: Some(5_000),
            })
        );
        assert_eq!(build_listing(&[u64::MAX, 1], Some(5_000)), None);
    }

    #[test]
    fn latest_snapshot_ids_groups_trailing_maximum_timestamp() {
        let empty: [(u64, i64); 0] = [];
        assert_eq!(latest_snapshot_ids(empty.into_iter()), (None, Vec::new()));

        assert_eq!(
            latest_snapshot_ids([(1_u64, 100)].into_iter()),
            (Some(100), vec![1])
        );
        assert_eq!(
            latest_snapshot_ids([(1_u64, 100), (2, 200), (3, 300)].into_iter()),
            (Some(300), vec![3])
        );
        assert_eq!(
            latest_snapshot_ids([(1_u64, 100), (2, 200), (3, 200)].into_iter()),
            (Some(200), vec![3, 2])
        );
        assert_eq!(
            latest_snapshot_ids([(1_u64, 50), (2, 50), (3, 50)].into_iter()),
            (Some(50), vec![3, 2, 1])
        );
        assert_eq!(
            latest_snapshot_ids([(1_u64, 100), (2, 100), (3, 200)].into_iter()),
            (Some(200), vec![3])
        );
    }

    #[test]
    fn record_visit_outcome_maps_limits_to_bounds_refusal() {
        assert!(matches!(
            record_visit_outcome::<(), Infallible>(Ok(())),
            Ok(Ok(()))
        ));
        assert!(matches!(
            record_visit_outcome::<(), Infallible>(Err(RecordVisitError::Limit(
                RecordVisitLimit::Rows { max: 10 },
            ))),
            Ok(Err(Refusal::Bounds))
        ));
        assert!(matches!(
            record_visit_outcome::<(), Infallible>(Err(RecordVisitError::Limit(
                RecordVisitLimit::Bytes { max: 100 },
            ))),
            Ok(Err(Refusal::Bounds))
        ));
        assert!(matches!(
            record_visit_outcome::<(), Infallible>(Err(RecordVisitError::Store(
                StoreError::StoredRow,
            ))),
            Err(RecordVisitError::Store(StoreError::StoredRow))
        ));
    }

    #[test]
    fn conversions_preserve_record_row_and_scope_fields() -> anyhow::Result<()> {
        anyhow::ensure!(
            key("111111111111", "us-east-1", "AWS::EC2::Instance", "i-1")
                == Key {
                    account: "111111111111".to_owned(),
                    region: "us-east-1".to_owned(),
                    kind: "AWS::EC2::Instance".to_owned(),
                    id: "i-1".to_owned(),
                }
        );

        let record = stored_record(&RecordRef {
            account: "111111111111",
            region: "us-east-1",
            kind: "AWS::EC2::Instance",
            id: "i-1",
            record: b"cbor-bytes",
        });
        anyhow::ensure!(
            record
                == StoredRecord {
                    key: key("111111111111", "us-east-1", "AWS::EC2::Instance", "i-1"),
                    record: b"cbor-bytes".to_vec(),
                }
        );

        let tagged = stored_row(
            resource_row("i-1", false, true).map_err(|error| anyhow::anyhow!("{error}"))?,
        );
        anyhow::ensure!(
            tagged
                == StoredRow {
                    key: key("111111111111", "us-east-1", "AWS::EC2::Instance", "i-1"),
                    first_seen_ms: 100,
                    last_changed_ms: 200,
                    tags: vec![("env".to_owned(), "prod".to_owned())],
                    tag: Some(StoredTag {
                        coverage: TagCoverage::Complete,
                        observed_at_ms: 300,
                        last_complete_at_ms: Some(250),
                        producer: inventory_core::inventory::TagSource::Inline,
                    }),
                }
        );

        let untagged = stored_row(
            resource_row("i-2", false, false).map_err(|error| anyhow::anyhow!("{error}"))?,
        );
        anyhow::ensure!(untagged.tags.is_empty());
        anyhow::ensure!(untagged.tag.is_none());

        let scope = stored_scope(
            scope_outcome("global", "DescribeInstances", ScopeOutcome::Complete, false)
                .map_err(|error| anyhow::anyhow!("{error}"))?,
        );
        anyhow::ensure!(
            scope
                == StoredScope {
                    account: "111111111111".to_owned(),
                    region: "global".to_owned(),
                    service: "ec2".to_owned(),
                    operation: "DescribeInstances".to_owned(),
                    outcome: ScopeOutcome::Complete,
                }
        );

        Ok(())
    }

    #[test]
    fn row_accumulator_continues_until_past_max_or_no_next() -> anyhow::Result<()> {
        let mut accumulator = RowAccumulator::new(2);

        let next_1 = accumulator.push_page(ResourceRowSlice {
            rows: vec![
                resource_row("i-1", false, true).map_err(|error| anyhow::anyhow!("{error}"))?,
            ],
            next: Some(cursor("i-1")),
            truncated: true,
        });
        anyhow::ensure!(next_1 == Some(cursor("i-1")));

        let next_2 = accumulator.push_page(ResourceRowSlice {
            rows: vec![
                resource_row("i-2", false, false).map_err(|error| anyhow::anyhow!("{error}"))?,
            ],
            next: Some(cursor("i-2")),
            truncated: false,
        });
        anyhow::ensure!(next_2 == Some(cursor("i-2")));

        let next_3 = accumulator.push_page(ResourceRowSlice {
            rows: vec![
                resource_row("i-3", false, false).map_err(|error| anyhow::anyhow!("{error}"))?,
            ],
            next: Some(cursor("i-3")),
            truncated: false,
        });
        anyhow::ensure!(next_3.is_none());

        let (rows, rows_truncated) = accumulator.into_parts();
        anyhow::ensure!(rows.len() == 3);
        anyhow::ensure!(!rows_truncated);

        let mut finished = RowAccumulator::new(5);
        let done = finished.push_page(ResourceRowSlice {
            rows: vec![
                resource_row("i-1", false, false).map_err(|error| anyhow::anyhow!("{error}"))?,
            ],
            next: None,
            truncated: false,
        });
        anyhow::ensure!(done.is_none());
        let (next_rows, next_rows_truncated) = finished.into_parts();
        anyhow::ensure!(next_rows.len() == 1);
        anyhow::ensure!(!next_rows_truncated);

        Ok(())
    }

    #[test]
    fn row_accumulator_stops_immediately_on_tags_truncated() -> anyhow::Result<()> {
        let mut accumulator = RowAccumulator::new(10);

        let next_1 = accumulator.push_page(ResourceRowSlice {
            rows: vec![
                resource_row("i-1", false, true).map_err(|error| anyhow::anyhow!("{error}"))?,
                resource_row("i-2", true, true).map_err(|error| anyhow::anyhow!("{error}"))?,
            ],
            next: Some(cursor("i-2")),
            truncated: false,
        });
        anyhow::ensure!(next_1.is_none());

        let next_2 = accumulator.push_page(ResourceRowSlice {
            rows: vec![
                resource_row("i-3", false, false).map_err(|error| anyhow::anyhow!("{error}"))?,
            ],
            next: Some(cursor("i-3")),
            truncated: false,
        });
        anyhow::ensure!(next_2.is_none());

        let (rows, rows_truncated) = accumulator.into_parts();
        anyhow::ensure!(rows.len() == 3);
        anyhow::ensure!(rows_truncated);

        Ok(())
    }

    #[test]
    fn scope_accumulator_folds_pages_and_enforces_coverage_bound() -> anyhow::Result<()> {
        let mut accumulator = ScopeAccumulator::new();

        let next_1 = accumulator
            .push_page(ScopeOutcomePage {
                rows: vec![
                    scope_outcome(
                        "us-east-1",
                        "DescribeInstances",
                        ScopeOutcome::Complete,
                        false,
                    )
                    .map_err(|error| anyhow::anyhow!("{error}"))?,
                    scope_outcome(
                        "us-east-1",
                        "DescribeVolumes",
                        ScopeOutcome::Complete,
                        false,
                    )
                    .map_err(|error| anyhow::anyhow!("{error}"))?,
                ],
                next: Some(vec![1_u8].into_boxed_slice()),
            })
            .map_err(|refusal| anyhow::anyhow!("{}", refusal.as_str()))?;
        anyhow::ensure!(next_1 == Some(vec![1_u8].into_boxed_slice()));

        let next_2 = accumulator
            .push_page(ScopeOutcomePage {
                rows: vec![
                    scope_outcome("us-east-1", "DescribeInstances", ScopeOutcome::Failed, true)
                        .map_err(|error| anyhow::anyhow!("{error}"))?,
                    scope_outcome("us-east-1", "DescribeVolumes", ScopeOutcome::Complete, true)
                        .map_err(|error| anyhow::anyhow!("{error}"))?,
                ],
                next: None,
            })
            .map_err(|refusal| anyhow::anyhow!("{}", refusal.as_str()))?;
        anyhow::ensure!(next_2.is_none());

        anyhow::ensure!(
            accumulator.into_scopes()
                == vec![
                    StoredScope {
                        account: "111111111111".to_owned(),
                        region: "us-east-1".to_owned(),
                        service: "ec2".to_owned(),
                        operation: "DescribeInstances".to_owned(),
                        outcome: ScopeOutcome::Partial,
                    },
                    StoredScope {
                        account: "111111111111".to_owned(),
                        region: "us-east-1".to_owned(),
                        service: "ec2".to_owned(),
                        operation: "DescribeVolumes".to_owned(),
                        outcome: ScopeOutcome::Complete,
                    },
                ]
        );

        let mut bounded = ScopeAccumulator::new();
        let mut rows = Vec::with_capacity(MAX_SWEEP_COVERAGE);
        for index in 0..MAX_SWEEP_COVERAGE {
            rows.push(
                scope_outcome(
                    "us-east-1",
                    &format!("Op{index}"),
                    ScopeOutcome::Complete,
                    false,
                )
                .map_err(|error| anyhow::anyhow!("{error}"))?,
            );
        }
        let filled = bounded
            .push_page(ScopeOutcomePage { rows, next: None })
            .map_err(|refusal| anyhow::anyhow!("{}", refusal.as_str()))?;
        anyhow::ensure!(filled.is_none());

        let duplicate = bounded
            .push_page(ScopeOutcomePage {
                rows: vec![
                    scope_outcome("us-east-1", "Op0", ScopeOutcome::Failed, true)
                        .map_err(|error| anyhow::anyhow!("{error}"))?,
                ],
                next: None,
            })
            .map_err(|refusal| anyhow::anyhow!("{}", refusal.as_str()))?;
        anyhow::ensure!(duplicate.is_none());

        let overflow = bounded.push_page(ScopeOutcomePage {
            rows: vec![
                scope_outcome("us-east-1", "OverflowOp", ScopeOutcome::Complete, false)
                    .map_err(|error| anyhow::anyhow!("{error}"))?,
            ],
            next: None,
        });
        anyhow::ensure!(overflow == Err(Refusal::Bounds));

        Ok(())
    }
}
