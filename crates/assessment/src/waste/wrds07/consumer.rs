//! Binds RDS waste policy results to the current assessment finding that
//! supplied their deployed observation. No pricing quote or billing period is
//! synthesized; hygiene and retained-storage results remain explicitly unpriced.
use crate::evidence::view::{AssessmentView, FindingView};

use super::{
    Assessment, CheckId, Classification, CleanupGuidance, DeployedDb, ObservationWindow,
    ReservedDbScope, ResultItem, assess_deployed,
};

pub const MAX_RDS_REPORT_ROWS: usize = crate::evidence::view::MAX_FINDINGS;
pub const MAX_RDS_RESERVATION_SCOPES: usize = 4096;

/// An observation paired by its producer with the exact assessment finding
/// whose AWS evidence it represents. The consumer verifies that finding is
/// current, RDS-specific, and belongs to the resource/check before publishing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoundDeployedDb<'view> {
    pub finding: FindingView<'view>,
    pub deployed: DeployedDb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReportAssessmentError {
    #[error("RDS report batch exceeds the supported finding count")]
    TooManyRows,
    #[error("RDS observation is not bound to one current assessment finding")]
    NotCurrentFinding,
    #[error("duplicate RDS finding binding has conflicting deployed evidence")]
    ConflictingDuplicate,
    #[error("unable to allocate RDS report assessment")]
    Allocation,
}

/// One policy result joined to the current report finding and its selected
/// evidence reference and period. Monetary amounts are intentionally absent:
/// neither policy currently has a proven price component and period.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RdsReportItem<'view> {
    finding: FindingView<'view>,
    result: ResultItem,
}

impl<'view> RdsReportItem<'view> {
    pub fn finding(&self) -> FindingView<'view> {
        self.finding
    }

    pub fn check(&self) -> CheckId {
        self.result.check
    }

    pub fn evidence(&self) -> super::Evidence {
        self.result.evidence
    }

    pub fn classification(&self) -> Classification {
        self.result.classification
    }

    pub fn cleanup_guidance(&self) -> CleanupGuidance {
        self.result.cleanup_guidance
    }
}

/// A complete batch-to-report consumer result. Each check/resource pair occurs
/// once; a rejected call returns no partial or stale successful publication.
#[derive(Clone, Debug, PartialEq)]
pub struct RdsReportAssessment<'view> {
    items: Vec<RdsReportItem<'view>>,
}

impl<'view> RdsReportAssessment<'view> {
    pub fn items(&self) -> &[RdsReportItem<'view>] {
        &self.items
    }
}

fn same_finding(left: FindingView<'_>, right: FindingView<'_>) -> bool {
    left.finding() == right.finding()
        && left.resource() == right.resource()
        && left.rank() == right.rank()
        && left.stable_id() == right.stable_id()
}

fn is_historical(view: &AssessmentView<'_>, finding: FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .any(|candidate| same_finding(*candidate, finding))
}

fn is_current(view: &AssessmentView<'_>, finding: FindingView<'_>) -> bool {
    let mut matches = view.sections().iter().flat_map(|section| {
        section
            .findings()
            .iter()
            .filter(|candidate| same_finding(**candidate, finding))
    });
    matches.next().is_some() && matches.next().is_none() && !is_historical(view, finding)
}

fn expected_check(row: BoundDeployedDb<'_>) -> Option<CheckId> {
    super::decision::report_check_for_lifecycle(row.deployed.lifecycle)
}

fn validate_binding(view: &AssessmentView<'_>, row: BoundDeployedDb<'_>) -> bool {
    let Some(check) = expected_check(row) else {
        return false;
    };
    let finding = row.finding;
    is_current(view, finding)
        && finding.resource().kind.as_str() == "AWS::RDS::DBInstance"
        && finding.finding().subject_key() == finding.resource().id.as_str().as_bytes()
        && *finding.resource().digest().as_bytes() == row.deployed.subject
        && finding.finding().rule_id() == check.as_str().as_bytes()
}

fn deduplicate_rows<'view>(
    rows: &[BoundDeployedDb<'view>],
) -> Result<Vec<BoundDeployedDb<'view>>, ReportAssessmentError> {
    let mut unique = Vec::new();
    unique
        .try_reserve_exact(rows.len())
        .map_err(|_| ReportAssessmentError::Allocation)?;
    for row in rows {
        let check = expected_check(*row).ok_or(ReportAssessmentError::NotCurrentFinding)?;
        if let Some(previous) = unique.iter().find(|previous: &&BoundDeployedDb<'view>| {
            expected_check(**previous) == Some(check)
                && previous.deployed.subject == row.deployed.subject
        }) {
            if previous.deployed != row.deployed || !same_finding(previous.finding, row.finding) {
                return Err(ReportAssessmentError::ConflictingDuplicate);
            }
            continue;
        }
        unique.push(*row);
    }
    Ok(unique)
}

/// Evaluate deployed RDS observations and bind every emitted check to the
/// exact current finding supplied with that observation. The view's existing
/// evidence source/reference/period remain authoritative; no finding or price
/// is fabricated. An omitted interval or dependency is retained as not-assessed.
pub fn assess_report<'view>(
    view: &'view AssessmentView<'_>,
    deployed: &[BoundDeployedDb<'view>],
    reservations: &[ReservedDbScope],
    window: Option<ObservationWindow>,
) -> Result<RdsReportAssessment<'view>, ReportAssessmentError> {
    if deployed.len() > MAX_RDS_REPORT_ROWS || reservations.len() > MAX_RDS_RESERVATION_SCOPES {
        return Err(ReportAssessmentError::TooManyRows);
    }
    if deployed.iter().any(|row| !validate_binding(view, *row)) {
        return Err(ReportAssessmentError::NotCurrentFinding);
    }
    let unique = deduplicate_rows(deployed)?;
    let mut deployed_facts = Vec::new();
    deployed_facts
        .try_reserve_exact(unique.len())
        .map_err(|_| ReportAssessmentError::Allocation)?;
    deployed_facts.extend(unique.iter().map(|row| row.deployed));
    let assessment: Assessment = assess_deployed(&deployed_facts, reservations, window);
    let mut items = Vec::new();
    items
        .try_reserve_exact(assessment.items.len())
        .map_err(|_| ReportAssessmentError::Allocation)?;
    for result in assessment.items {
        let check = result.check;
        let finding = unique
            .iter()
            .find(|row| {
                super::decision::report_check_matches(row.deployed.lifecycle, check)
                    && row.deployed.subject == result.subject
            })
            .map(|row| row.finding)
            .ok_or(ReportAssessmentError::NotCurrentFinding)?;
        items.push(RdsReportItem { finding, result });
    }
    items.sort_unstable_by(|left, right| {
        left.finding
            .resource()
            .cmp(right.finding.resource())
            .then_with(|| left.result.check.as_str().cmp(right.result.check.as_str()))
    });
    Ok(RdsReportAssessment { items })
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::ReservationScope;
    use super::*;
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        Finding, ReasonCode,
    };
    use crate::evidence::view::{
        ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
        SectionStatus, ViewBuilder,
    };
    use crate::report::csv::savings::{
        BillingPeriod, SavingsRecommendationInput, encode_savings_csv,
    };
    use crate::report::redaction::{RedactionPolicy, share_view};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
    use proptest::prelude::*;

    fn make_finding(
        key: &ResourceKey,
        check: CheckId,
        reference: u8,
        period: u64,
    ) -> Result<Finding, Box<dyn std::error::Error>> {
        let envelope = Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_735_689_600_000,
            1000,
            AmountBasis::Gross { usd_micros: 1 },
        )?;
        Ok(Finding::new(
            check.as_str().as_bytes(),
            b"1",
            key.id.as_str().as_bytes(),
            b"aws/rds/instances",
            EvidenceReference::from_bytes([reference; 32]),
            period,
            envelope,
        )?)
    }

    fn view_for<'a>(
        keys: &'a [ResourceKey],
        findings: &'a [Finding],
    ) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
        let finding_refs: Vec<_> = findings.iter().collect();
        let coverage: Vec<_> = keys
            .iter()
            .map(|key| {
                ResourceCoverageEvidence::new(
                    key,
                    Eligibility::Eligible,
                    true,
                    b"aws/rds/instances",
                )
            })
            .collect();
        let links: Vec<_> = keys
            .iter()
            .map(|key| (key, b"aws/rds/instances" as &[u8]))
            .collect();
        let mut builder = ViewBuilder::new();
        builder.add_section(SectionInput {
            id: "rds-waste",
            status: SectionStatus::Partial,
            findings: &finding_refs,
            eligible_resources: ResourceDenominator::Known {
                eligible: u32::try_from(keys.len())?,
                observed: u32::try_from(keys.len())?,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        })?;
        Ok(builder.finish())
    }

    fn key(id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::RDS::DBInstance")?,
            id: ResourceId::parse(id)?,
        })
    }

    fn scope() -> ReservationScope {
        ReservationScope {
            account: 7,
            region: 2,
            engine: 3,
            db_class: 4,
            multi_az: false,
        }
    }

    fn deployed(key: &ResourceKey, lifecycle: super::super::Lifecycle) -> DeployedDb {
        DeployedDb {
            subject: *key.digest().as_bytes(),
            scope: Some(scope()),
            lifecycle,
            status_age_hours: Some(24),
            continuously_stopped: Some(true),
            retained_storage_gib: Some(100),
            deletion_protected: Some(false),
            backup_retention_blocks_deletion: Some(false),
        }
    }

    #[test]
    pub(in crate::waste::wrds07) fn current_report_batch_is_id_bound_unpriced_and_recovers_after_rejection()
    -> Result<(), Box<dyn std::error::Error>> {
        let available_key = key("db-live")?;
        let stopped_key = key("db-stopped")?;
        let keys = [available_key.clone(), stopped_key.clone()];
        let findings = [
            make_finding(&available_key, CheckId::UnmatchedReservedDb, 31, 7)?,
            make_finding(&stopped_key, CheckId::StoppedRetainedCapacity, 32, 8)?,
        ];
        let view = view_for(&keys, &findings)?;
        let mut bound = Vec::new();
        for finding in view.findings() {
            let lifecycle = if finding.finding().rule_id()
                == CheckId::UnmatchedReservedDb.as_str().as_bytes()
            {
                super::super::Lifecycle::Available
            } else {
                super::super::Lifecycle::Stopped
            };
            let row_key = if lifecycle == super::super::Lifecycle::Available {
                &available_key
            } else {
                &stopped_key
            };
            bound.push(BoundDeployedDb {
                finding,
                deployed: deployed(row_key, lifecycle),
            });
        }
        let reservations = [ReservedDbScope {
            scope: scope(),
            reserved_units: Some(2),
            active_matching_units: Some(1),
            continuously_unmatched: Some(true),
        }];
        let accepted = assess_report(
            &view,
            &bound,
            &reservations,
            Some(ObservationWindow {
                lookback_hours: 24,
                observed_hours: 24,
            }),
        )?;
        assert_eq!(accepted.items().len(), 2);
        let unmatched = accepted
            .items()
            .iter()
            .find(|item| item.check() == CheckId::UnmatchedReservedDb)
            .ok_or("unmatched finding result missing")?;
        let stopped = accepted
            .items()
            .iter()
            .find(|item| item.check() == CheckId::StoppedRetainedCapacity)
            .ok_or("stopped finding result missing")?;
        assert_eq!(
            unmatched
                .finding()
                .finding()
                .selected_provenance()
                .evidence_reference(),
            EvidenceReference::from_bytes([31; 32])
        );
        assert_eq!(stopped.finding().finding().period(), 8);
        assert_eq!(
            unmatched.classification(),
            Classification::Unpriced {
                reason: super::super::UnpricedReason::ReservationCommitmentNotAvoidable,
            }
        );
        assert_eq!(
            stopped.classification(),
            Classification::Unpriced {
                reason: super::super::UnpricedReason::RetainedStoragePriceUnbound,
            }
        );
        assert_eq!(stopped.cleanup_guidance(), CleanupGuidance::ReviewOnly);
        assert_eq!(
            unmatched.evidence().subject,
            *available_key.digest().as_bytes()
        );
        assert_eq!(stopped.evidence().retained_storage_gib, Some(100));
        assert!(
            accepted
                .items()
                .iter()
                .all(|item| matches!(item.classification(), Classification::Unpriced { .. }))
        );

        let missing = assess_report(&view, &bound, &reservations, None)?;
        assert!(
            missing
                .items()
                .iter()
                .all(|item| matches!(item.classification(), Classification::NotAssessed(_)))
        );
        assert_eq!(
            assess_report(
                &view,
                &bound,
                &reservations,
                Some(ObservationWindow {
                    lookback_hours: 24,
                    observed_hours: 24,
                })
            )?
            .items(),
            accepted.items()
        );
        let no_cost_consent = RedactionPolicy::new(&[], &[], &[]);
        let safe = share_view(&view, &no_cost_consent)?;
        assert!(!safe.cost_consent());
        assert_eq!(safe.findings().count(), 2);
        let first_accepted = accepted
            .items()
            .first()
            .ok_or("accepted report item missing")?;
        let no_amount = SavingsRecommendationInput::new(
            first_accepted.finding(),
            None,
            "USD",
            BillingPeriod::Monthly,
        )?;
        let csv = encode_savings_csv(&view, &safe, &[no_amount])?;
        assert!(csv.ends_with(",,USD,monthly,unknown\r\n"));
        assert!(
            accepted
                .items()
                .iter()
                .all(|item| matches!(item.classification(), Classification::Unpriced { .. }))
        );
        Ok(())
    }

    #[test]
    pub(in crate::waste::wrds07) fn stale_or_conflicting_report_binding_is_rejected_without_partial_output()
    -> Result<(), Box<dyn std::error::Error>> {
        let resource = key("db-live")?;
        let keys = [resource.clone()];
        let findings = [make_finding(
            &resource,
            CheckId::UnmatchedReservedDb,
            41,
            9,
        )?];
        let view = view_for(&keys, &findings)?;
        let finding_view = view.findings().next().ok_or("finding missing")?;
        let good = BoundDeployedDb {
            finding: finding_view,
            deployed: deployed(&resource, super::super::Lifecycle::Available),
        };
        let reservations = [ReservedDbScope {
            scope: scope(),
            reserved_units: Some(2),
            active_matching_units: Some(1),
            continuously_unmatched: Some(true),
        }];
        let accepted = assess_report(
            &view,
            &[good],
            &reservations,
            Some(ObservationWindow {
                lookback_hours: 24,
                observed_hours: 24,
            }),
        )?;
        assert_eq!(accepted.items().len(), 1);
        let exact_duplicate = assess_report(
            &view,
            &[good, good],
            &reservations,
            Some(ObservationWindow {
                lookback_hours: 24,
                observed_hours: 24,
            }),
        )?;
        assert_eq!(exact_duplicate.items().len(), 1);
        let only_duplicate = exact_duplicate
            .items()
            .first()
            .ok_or("deduplicated result missing")?;
        assert_eq!(only_duplicate.check(), CheckId::UnmatchedReservedDb);
        assert_eq!(only_duplicate.finding(), finding_view);
        let reservation = match reservations.first() {
            Some(reservation) => *reservation,
            None => return Err("reservation fixture missing".into()),
        };
        let excessive_reservations =
            vec![reservation; MAX_RDS_RESERVATION_SCOPES.saturating_add(1)];
        assert_eq!(
            assess_report(
                &view,
                &[good],
                &excessive_reservations,
                Some(ObservationWindow {
                    lookback_hours: 24,
                    observed_hours: 24,
                }),
            ),
            Err(ReportAssessmentError::TooManyRows),
        );
        let mut changed = good;
        changed.deployed.retained_storage_gib = Some(200);
        assert_eq!(
            assess_report(
                &view,
                &[good, changed],
                &reservations,
                Some(ObservationWindow {
                    lookback_hours: 24,
                    observed_hours: 24,
                })
            ),
            Err(ReportAssessmentError::ConflictingDuplicate)
        );
        let wrong_kind = ResourceKey {
            kind: Kind::parse("AWS::RDS::DBCluster")?,
            ..resource.clone()
        };
        let wrong = BoundDeployedDb {
            finding: finding_view,
            deployed: deployed(&wrong_kind, super::super::Lifecycle::Available),
        };
        assert_eq!(
            assess_report(
                &view,
                &[wrong],
                &reservations,
                Some(ObservationWindow {
                    lookback_hours: 24,
                    observed_hours: 24,
                })
            ),
            Err(ReportAssessmentError::NotCurrentFinding)
        );
        let stale_key = ResourceKey {
            id: ResourceId::parse("db-old")?,
            ..resource.clone()
        };
        let stale = BoundDeployedDb {
            finding: finding_view,
            deployed: deployed(&stale_key, super::super::Lifecycle::Available),
        };
        assert_eq!(
            assess_report(
                &view,
                &[stale],
                &reservations,
                Some(ObservationWindow {
                    lookback_hours: 24,
                    observed_hours: 24,
                })
            ),
            Err(ReportAssessmentError::NotCurrentFinding)
        );
        assert_eq!(
            assess_report(
                &view,
                &[good],
                &reservations,
                Some(ObservationWindow {
                    lookback_hours: 24,
                    observed_hours: 24,
                }),
            )?
            .items(),
            accepted.items(),
        );
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 32,
            rng_seed: proptest::test_runner::RngSeed::Fixed(707),
            ..ProptestConfig::default()
        })]

        #[test]
        fn report_binding_is_order_and_exact_duplicate_invariant(
            account in 1_u64..=3,
            region in 1_u32..=4,
            engine in 1_u32..=5,
            db_class in 1_u32..=6,
            multi_az in any::<bool>(),
            active in 0_i128..=8,
            reverse in any::<bool>(),
            duplicate in any::<bool>(),
        ) {
            let scope = ReservationScope { account, region, engine, db_class, multi_az };
            let keys = match [
                key("db-prop-live-a"),
                key("db-prop-live-b"),
                key("db-prop-stopped"),
            ] {
                [Ok(live_a), Ok(live_b), Ok(stopped)] => [live_a, live_b, stopped],
                _ => return Err(TestCaseError::fail("fixed RDS fixture keys are invalid")),
            };
            let [live_a_key, live_b_key, stopped_key] = &keys;
            let findings = match [
                make_finding(live_a_key, CheckId::UnmatchedReservedDb, 71, 11),
                make_finding(live_b_key, CheckId::UnmatchedReservedDb, 73, 13),
                make_finding(stopped_key, CheckId::StoppedRetainedCapacity, 72, 12),
            ] {
                [Ok(live_a), Ok(live_b), Ok(stopped)] => [live_a, live_b, stopped],
                _ => return Err(TestCaseError::fail("fixed RDS fixture findings are invalid")),
            };
            let view = match view_for(&keys, &findings) {
                Ok(view) => view,
                Err(_) => return Err(TestCaseError::fail("fixed RDS assessment view is invalid")),
            };
            let mut rows = Vec::new();
            for finding in view.findings() {
                let row_key = match keys.iter().find(|key| {
                    key.id.as_str().as_bytes() == finding.finding().subject_key()
                }) {
                    Some(key) => key,
                    None => return Err(TestCaseError::fail("RDS finding has no fixture resource")),
                };
                let lifecycle = if finding.finding().rule_id()
                    == CheckId::UnmatchedReservedDb.as_str().as_bytes()
                {
                    super::super::Lifecycle::Available
                } else {
                    super::super::Lifecycle::Stopped
                };
                let mut deployed = deployed(row_key, lifecycle);
                deployed.scope = Some(scope);
                rows.push(BoundDeployedDb { finding, deployed });
            }
            if reverse {
                rows.reverse();
            }
            if duplicate {
                let original = rows.clone();
                rows.extend(original);
            }
            let reservations = [ReservedDbScope {
                scope,
                reserved_units: active.checked_add(1),
                active_matching_units: Some(active),
                continuously_unmatched: Some(true),
            }];
            let actual = match assess_report(
                &view,
                &rows,
                &reservations,
                Some(ObservationWindow { lookback_hours: 24, observed_hours: 24 }),
            ) {
                Ok(assessment) => assessment,
                Err(error) => return Err(TestCaseError::fail(format!("valid generated report rejected: {error}"))),
            };

            prop_assert_eq!(actual.items().len(), 3);
            let unmatched = actual.items().iter()
                .find(|item| item.check() == CheckId::UnmatchedReservedDb);
            let stopped = actual.items().iter()
                .find(|item| item.check() == CheckId::StoppedRetainedCapacity);
            prop_assert!(unmatched.is_some(), "unmatched reservation result must be present");
            prop_assert!(stopped.is_some(), "stopped retained-capacity result must be present");
            let unmatched = unmatched.ok_or_else(|| TestCaseError::fail("unmatched RDS result missing"))?;
            let stopped = stopped.ok_or_else(|| TestCaseError::fail("stopped RDS result missing"))?;

            prop_assert_eq!(unmatched.finding().finding().period(), 11);
            prop_assert_eq!(unmatched.finding().finding().selected_provenance().evidence_reference(), EvidenceReference::from_bytes([71; 32]));
            prop_assert_eq!(unmatched.evidence().subject, *live_a_key.digest().as_bytes());
            prop_assert_eq!(unmatched.finding().resource(), live_a_key);
            let unmatched_second = actual.items().iter()
                .find(|item| item.check() == CheckId::UnmatchedReservedDb && item.finding().finding().period() == 13);
            prop_assert!(unmatched_second.is_some(), "second unmatched reservation result must be present");
            let unmatched_second = unmatched_second.ok_or_else(|| TestCaseError::fail("second unmatched RDS result missing"))?;
            prop_assert_eq!(unmatched_second.finding().finding().selected_provenance().evidence_reference(), EvidenceReference::from_bytes([73; 32]));
            prop_assert_eq!(unmatched_second.evidence().subject, *live_b_key.digest().as_bytes());
            prop_assert_eq!(unmatched_second.finding().resource(), live_b_key);
            prop_assert_eq!(unmatched_second.evidence().reservation_scope, Some(scope));
            prop_assert_eq!(unmatched.evidence().deployed_scope, Some(scope));
            prop_assert_eq!(unmatched.evidence().reserved_units, active.checked_add(1));
            prop_assert_eq!(unmatched.evidence().active_matching_units, Some(active));
            prop_assert_eq!(unmatched.classification(), Classification::Unpriced {
                reason: super::super::UnpricedReason::ReservationCommitmentNotAvoidable,
            });

            prop_assert_eq!(stopped.finding().finding().period(), 12);
            prop_assert_eq!(stopped.finding().finding().selected_provenance().evidence_reference(), EvidenceReference::from_bytes([72; 32]));
            prop_assert_eq!(stopped.evidence().deployed_scope, Some(scope));
            prop_assert_eq!(stopped.evidence().retained_storage_gib, Some(100));
            prop_assert_eq!(stopped.classification(), Classification::Unpriced {
                reason: super::super::UnpricedReason::RetainedStoragePriceUnbound,
            });
            prop_assert_eq!(stopped.cleanup_guidance(), CleanupGuidance::ReviewOnly);
        }

        #[test]
        fn report_row_limit_deduplicates_at_bound_and_rejects_above(
            row_count in             prop_oneof![
                Just(1_usize),
                Just(MAX_RDS_REPORT_ROWS),
                Just(MAX_RDS_REPORT_ROWS.saturating_add(1)),
                1_usize..=MAX_RDS_REPORT_ROWS.saturating_add(1),
            ],
        ) {
            let resource = match key("db-prop-bound") {
                Ok(resource) => resource,
                Err(_) => return Err(TestCaseError::fail("fixed RDS fixture key is invalid")),
            };
            let finding = match make_finding(&resource, CheckId::UnmatchedReservedDb, 81, 13) {
                Ok(finding) => finding,
                Err(_) => return Err(TestCaseError::fail("fixed RDS fixture finding is invalid")),
            };
            let keys = [resource.clone()];
            let findings = [finding];
            let view = match view_for(&keys, &findings) {
                Ok(view) => view,
                Err(_) => return Err(TestCaseError::fail("fixed RDS assessment view is invalid")),
            };
            let finding = match view.findings().next() {
                Some(finding) => finding,
                None => return Err(TestCaseError::fail("fixed RDS finding missing from view")),
            };
            let row = BoundDeployedDb {
                finding,
                deployed: deployed(&resource, super::super::Lifecycle::Available),
            };
            let rows = vec![row; row_count];
            let reservations = [ReservedDbScope {
                scope: scope(),
                reserved_units: Some(2),
                active_matching_units: Some(1),
                continuously_unmatched: Some(true),
            }];
            let result = assess_report(
                &view,
                &rows,
                &reservations,
                Some(ObservationWindow { lookback_hours: 24, observed_hours: 24 }),
            );
            if row_count > MAX_RDS_REPORT_ROWS {
                prop_assert_eq!(result, Err(ReportAssessmentError::TooManyRows));
            } else {
                let assessment = result.map_err(|error| TestCaseError::fail(format!("in-bound duplicate rows rejected: {error}")))?;
                prop_assert_eq!(assessment.items().len(), 1);
                let item = assessment.items().first()
                    .ok_or_else(|| TestCaseError::fail("bounded RDS result missing"))?;
                prop_assert_eq!(item.check(), CheckId::UnmatchedReservedDb);
                prop_assert_eq!(item.finding().finding().period(), 13);
                prop_assert_eq!(item.evidence().reserved_units, Some(2));
                prop_assert_eq!(item.evidence().active_matching_units, Some(1));
                prop_assert_eq!(item.classification(), Classification::Unpriced {
                    reason: super::super::UnpricedReason::ReservationCommitmentNotAvoidable,
                });
            }
        }
    }

    #[test]
    fn report_binding_order_is_stable_for_single_active_reservation()
    -> Result<(), Box<dyn std::error::Error>> {
        let scope = ReservationScope {
            account: 1,
            region: 1,
            engine: 1,
            db_class: 1,
            multi_az: false,
        };
        let live_a = key("db-prop-live-a")?;
        let live_b = key("db-prop-live-b")?;
        let stopped = key("db-prop-stopped")?;
        let keys = [live_a.clone(), live_b.clone(), stopped.clone()];
        let findings = [
            make_finding(&live_a, CheckId::UnmatchedReservedDb, 71, 11)?,
            make_finding(&live_b, CheckId::UnmatchedReservedDb, 73, 13)?,
            make_finding(&stopped, CheckId::StoppedRetainedCapacity, 72, 12)?,
        ];
        let view = view_for(&keys, &findings)?;
        let mut rows = Vec::new();
        for finding in view.findings() {
            let row_key = keys
                .iter()
                .find(|key| key.id.as_str().as_bytes() == finding.finding().subject_key())
                .ok_or("RDS finding has no fixture resource")?;
            let lifecycle = if finding.finding().rule_id()
                == CheckId::UnmatchedReservedDb.as_str().as_bytes()
            {
                super::super::Lifecycle::Available
            } else {
                super::super::Lifecycle::Stopped
            };
            let mut row = deployed(row_key, lifecycle);
            row.scope = Some(scope);
            rows.push(BoundDeployedDb {
                finding,
                deployed: row,
            });
        }
        let reservations = [ReservedDbScope {
            scope,
            reserved_units: Some(1),
            active_matching_units: Some(0),
            continuously_unmatched: Some(true),
        }];
        let window = Some(ObservationWindow {
            lookback_hours: 24,
            observed_hours: 24,
        });
        let forward = assess_report(&view, &rows, &reservations, window)?;
        rows.reverse();
        let reversed = assess_report(&view, &rows, &reservations, window)?;
        assert_eq!(forward.items(), reversed.items());
        assert_eq!(forward.items().len(), 3);
        Ok(())
    }
}
