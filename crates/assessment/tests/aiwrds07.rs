use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::waste::wrds07::consumer::{
    BoundDeployedDb, ReportAssessmentError, assess_report,
};
use inventory_assessment::waste::wrds07::{
    CheckId, Classification, CleanupGuidance, DeployedDb, Evidence, Input, Lifecycle,
    NotAssessedReason, ObservationWindow, POLICIES, ReservationScope, ReservedDbScope,
    UnpricedReason, assess, assess_deployed, classify,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const SOURCE: &[u8] = b"aws/rds/instances";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
macro_rules! ensure {
    ($condition:expr $(, $($message:tt)*)?) => {
        if !$condition {
            return Err(std::io::Error::other(stringify!($condition)).into());
        }
    };
}

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(, $($message:tt)*)?) => {
        if $left != $right {
            return Err(std::io::Error::other(concat!(
                stringify!($left),
                " == ",
                stringify!($right)
            ))
            .into());
        }
    };
}

fn threshold(check: CheckId) -> Result<i128, Box<dyn std::error::Error>> {
    POLICIES
        .iter()
        .find(|policy| policy.id == check)
        .map(|policy| policy.threshold_hours)
        .ok_or_else(|| std::io::Error::other("RDS policy missing").into())
}

fn adjacent_hour(value: i128, delta: i128) -> Result<i128, Box<dyn std::error::Error>> {
    value
        .checked_add(delta)
        .ok_or_else(|| std::io::Error::other("policy threshold overflow").into())
}

macro_rules! test_value {
    ($result:expr) => {
        $result?
    };
}

fn at<T>(items: &[T], index: usize) -> Result<&T, Box<dyn std::error::Error>> {
    items
        .get(index)
        .ok_or_else(|| std::io::Error::other("test fixture element missing").into())
}

fn at_mut<T>(items: &mut [T], index: usize) -> Result<&mut T, Box<dyn std::error::Error>> {
    items
        .get_mut(index)
        .ok_or_else(|| std::io::Error::other("test fixture element missing").into())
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

fn resource(id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::RDS::DBInstance")?,
        id: ResourceId::parse(id)?,
    })
}

fn finding(
    key: &ResourceKey,
    check: CheckId,
    reference: u8,
    period: u64,
) -> Result<Finding, Box<dyn std::error::Error>> {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_AT_MS,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    Ok(Finding::new(
        check.as_str().as_bytes(),
        b"1",
        key.id.as_str().as_bytes(),
        SOURCE,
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
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE))
        .collect();
    let links: Vec<_> = keys.iter().map(|key| (key, SOURCE)).collect();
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
        observed_at_ms: OBSERVED_AT_MS,
    })?;
    Ok(builder.finish())
}

fn deployed(
    key: &ResourceKey,
    lifecycle: Lifecycle,
) -> Result<DeployedDb, Box<dyn std::error::Error>> {
    Ok(DeployedDb {
        subject: *key.digest().as_bytes(),
        scope: Some(scope()),
        lifecycle,
        status_age_hours: Some(threshold(CheckId::StoppedRetainedCapacity)?),
        continuously_stopped: Some(lifecycle == Lifecycle::Stopped),
        retained_storage_gib: Some(100),
        deletion_protected: Some(false),
        backup_retention_blocks_deletion: Some(false),
    })
}

fn reservation() -> ReservedDbScope {
    ReservedDbScope {
        scope: scope(),
        reserved_units: Some(2),
        active_matching_units: Some(1),
        continuously_unmatched: Some(true),
    }
}

fn window(lookback_hours: i128, observed_hours: i128) -> Option<ObservationWindow> {
    Some(ObservationWindow {
        lookback_hours,
        observed_hours,
    })
}

#[test]
fn report_consumer_preserves_ids_and_recovers_after_adverse_calls()
-> Result<(), Box<dyn std::error::Error>> {
    let unmatched_key = test_value!(resource("db-unmatched"));
    let stopped_key = test_value!(resource("db-stopped"));
    let keys = [unmatched_key.clone(), stopped_key.clone()];
    let findings = [
        test_value!(finding(&unmatched_key, CheckId::UnmatchedReservedDb, 31, 7)),
        test_value!(finding(
            &stopped_key,
            CheckId::StoppedRetainedCapacity,
            32,
            8
        )),
    ];
    let view = test_value!(view_for(&keys, &findings));
    let unmatched_finding = view
        .findings()
        .find(|finding| {
            finding.finding().rule_id() == CheckId::UnmatchedReservedDb.as_str().as_bytes()
        })
        .ok_or("unmatched finding missing")?;
    let stopped_finding = view
        .findings()
        .find(|finding| {
            finding.finding().rule_id() == CheckId::StoppedRetainedCapacity.as_str().as_bytes()
        })
        .ok_or("stopped finding missing")?;
    let rows = [
        BoundDeployedDb {
            finding: unmatched_finding,
            deployed: test_value!(deployed(&unmatched_key, Lifecycle::Available)),
        },
        BoundDeployedDb {
            finding: stopped_finding,
            deployed: test_value!(deployed(&stopped_key, Lifecycle::Stopped)),
        },
    ];
    let reservations = [reservation()];
    let unmatched_hours = test_value!(threshold(CheckId::UnmatchedReservedDb));
    let stopped_hours = test_value!(threshold(CheckId::StoppedRetainedCapacity));
    let accepted = test_value!(assess_report(
        &view,
        &rows,
        &reservations,
        window(unmatched_hours, stopped_hours),
    ));
    ensure_eq!(accepted.items().len(), 2);
    let unmatched = accepted
        .items()
        .iter()
        .find(|item| item.check() == CheckId::UnmatchedReservedDb)
        .ok_or("unmatched result missing")?;
    let stopped = accepted
        .items()
        .iter()
        .find(|item| item.check() == CheckId::StoppedRetainedCapacity)
        .ok_or("stopped result missing")?;
    ensure_eq!(
        unmatched.evidence().subject,
        *unmatched_key.digest().as_bytes()
    );
    ensure_eq!(unmatched.evidence().reserved_units, Some(2));
    ensure_eq!(unmatched.evidence().active_matching_units, Some(1));
    ensure_eq!(
        unmatched.classification(),
        Classification::Unpriced {
            reason: UnpricedReason::ReservationCommitmentNotAvoidable,
        }
    );
    ensure_eq!(unmatched.cleanup_guidance(), CleanupGuidance::NotApplicable);
    ensure_eq!(unmatched.finding().resource().id.as_str(), "db-unmatched");
    ensure_eq!(
        unmatched
            .finding()
            .finding()
            .selected_provenance()
            .evidence_reference(),
        EvidenceReference::from_bytes([31; 32])
    );
    ensure_eq!(unmatched.finding().finding().period(), 7);
    ensure_eq!(stopped.evidence().subject, *stopped_key.digest().as_bytes());
    ensure_eq!(stopped.evidence().retained_storage_gib, Some(100));
    ensure_eq!(
        stopped.classification(),
        Classification::Unpriced {
            reason: UnpricedReason::RetainedStoragePriceUnbound,
        }
    );
    ensure_eq!(stopped.cleanup_guidance(), CleanupGuidance::ReviewOnly);
    ensure_eq!(stopped.finding().resource().id.as_str(), "db-stopped");
    ensure_eq!(
        stopped
            .finding()
            .finding()
            .selected_provenance()
            .evidence_reference(),
        EvidenceReference::from_bytes([32; 32])
    );
    ensure_eq!(stopped.finding().finding().period(), 8);
    ensure!(
        accepted
            .items()
            .iter()
            .all(|item| matches!(item.classification(), Classification::Unpriced { .. }))
    );

    let fully_utilized_reservation = [ReservedDbScope {
        reserved_units: Some(2),
        active_matching_units: Some(2),
        ..reservation()
    }];
    let fully_utilized = test_value!(assess_report(
        &view,
        &[*test_value!(at(&rows, 0))],
        &fully_utilized_reservation,
        window(unmatched_hours, unmatched_hours),
    ));
    ensure!(
        fully_utilized.items().is_empty(),
        "an exactly utilized reservation must not publish unmatched-reservation findings"
    );
    let after_fully_utilized = test_value!(assess_report(
        &view,
        &[*test_value!(at(&rows, 0))],
        &reservations,
        window(unmatched_hours, unmatched_hours),
    ));
    ensure_eq!(after_fully_utilized.items().len(), 1);
    ensure_eq!(
        test_value!(at(after_fully_utilized.items(), 0)).classification(),
        Classification::Unpriced {
            reason: UnpricedReason::ReservationCommitmentNotAvoidable,
        }
    );

    let isolated_unmatched = test_value!(assess_report(
        &view,
        &[*test_value!(at(&rows, 0))],
        &reservations,
        window(unmatched_hours, unmatched_hours),
    ));
    ensure_eq!(isolated_unmatched.items().len(), 1);
    ensure_eq!(
        test_value!(at(isolated_unmatched.items(), 0)).check(),
        CheckId::UnmatchedReservedDb
    );
    ensure_eq!(
        test_value!(at(isolated_unmatched.items(), 0)).evidence(),
        unmatched.evidence()
    );
    ensure_eq!(
        test_value!(at(isolated_unmatched.items(), 0)).classification(),
        unmatched.classification()
    );
    let isolated_stopped = test_value!(assess_report(
        &view,
        &[*test_value!(at(&rows, 1))],
        &reservations,
        window(stopped_hours, stopped_hours),
    ));
    ensure_eq!(isolated_stopped.items().len(), 1);
    ensure_eq!(
        test_value!(at(isolated_stopped.items(), 0)).check(),
        CheckId::StoppedRetainedCapacity
    );
    ensure_eq!(
        test_value!(at(isolated_stopped.items(), 0)).evidence(),
        stopped.evidence()
    );
    ensure_eq!(
        test_value!(at(isolated_stopped.items(), 0)).classification(),
        stopped.classification()
    );

    let repeated = test_value!(assess_report(
        &view,
        &rows,
        &reservations,
        window(unmatched_hours, stopped_hours),
    ));
    ensure_eq!(repeated.items(), accepted.items());
    let duplicated = test_value!(assess_report(
        &view,
        &[
            *test_value!(at(&rows, 0)),
            *test_value!(at(&rows, 0)),
            *test_value!(at(&rows, 1)),
            *test_value!(at(&rows, 1)),
        ],
        &reservations,
        window(unmatched_hours, stopped_hours),
    ));
    ensure_eq!(duplicated.items(), accepted.items());

    let missing_window = test_value!(assess_report(&view, &rows, &reservations, None));
    ensure_eq!(missing_window.items().len(), 2);
    for check in [
        CheckId::UnmatchedReservedDb,
        CheckId::StoppedRetainedCapacity,
    ] {
        let item = missing_window
            .items()
            .iter()
            .find(|item| item.check() == check)
            .ok_or("missing-window ID result missing")?;
        ensure_eq!(
            item.evidence().subject,
            if check == CheckId::UnmatchedReservedDb {
                *unmatched_key.digest().as_bytes()
            } else {
                *stopped_key.digest().as_bytes()
            }
        );
        ensure!(matches!(
            item.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        ));
    }
    ensure!(missing_window.items().iter().all(|item| matches!(
        item.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    )));
    let recovered = test_value!(assess_report(
        &view,
        &rows,
        &reservations,
        window(unmatched_hours, stopped_hours),
    ));
    ensure_eq!(recovered.items(), accepted.items());

    for protected in [
        DeployedDb {
            deletion_protected: Some(true),
            ..test_value!(at(&rows, 1)).deployed
        },
        DeployedDb {
            backup_retention_blocks_deletion: Some(true),
            ..test_value!(at(&rows, 1)).deployed
        },
    ] {
        let mut guarded_rows = rows;
        test_value!(at_mut(&mut guarded_rows, 1)).deployed = protected;
        let guarded = test_value!(assess_report(
            &view,
            &guarded_rows,
            &reservations,
            window(unmatched_hours, stopped_hours),
        ));
        let guarded_stopped = guarded
            .items()
            .iter()
            .find(|item| item.check() == CheckId::StoppedRetainedCapacity)
            .ok_or("guarded stopped result missing")?;
        ensure_eq!(
            guarded_stopped.classification(),
            Classification::Unpriced {
                reason: UnpricedReason::RetainedStoragePriceUnbound,
            }
        );
        ensure_eq!(guarded_stopped.cleanup_guidance(), CleanupGuidance::Blocked);
    }

    let mut missing_scope = rows;
    test_value!(at_mut(&mut missing_scope, 0)).deployed.scope = None;
    let scope_unknown = test_value!(assess_report(
        &view,
        &missing_scope,
        &reservations,
        window(unmatched_hours, stopped_hours),
    ));
    let affected = scope_unknown
        .items()
        .iter()
        .find(|item| item.check() == CheckId::UnmatchedReservedDb)
        .ok_or("scope-affected result missing")?;
    ensure_eq!(
        affected.evidence().subject,
        *unmatched_key.digest().as_bytes()
    );
    ensure_eq!(
        affected.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    );
    let unaffected = scope_unknown
        .items()
        .iter()
        .find(|item| item.check() == CheckId::StoppedRetainedCapacity)
        .ok_or("unaffected result missing")?;
    ensure_eq!(unaffected.classification(), stopped.classification());
    let recovered_after_scope = test_value!(assess_report(
        &view,
        &rows,
        &reservations,
        window(unmatched_hours, stopped_hours),
    ));
    ensure_eq!(recovered_after_scope.items(), accepted.items());

    let mut conflicting = rows;
    test_value!(at_mut(&mut conflicting, 0))
        .deployed
        .retained_storage_gib = Some(200);
    ensure_eq!(
        assess_report(
            &view,
            &[
                *test_value!(at(&rows, 0)),
                *test_value!(at(&conflicting, 0)),
                *test_value!(at(&rows, 1)),
            ],
            &reservations,
            window(unmatched_hours, stopped_hours),
        ),
        Err(ReportAssessmentError::ConflictingDuplicate)
    );

    let mut wrong_lifecycle = rows;
    test_value!(at_mut(&mut wrong_lifecycle, 1))
        .deployed
        .lifecycle = Lifecycle::Available;
    ensure_eq!(
        assess_report(
            &view,
            &wrong_lifecycle,
            &reservations,
            window(unmatched_hours, stopped_hours),
        ),
        Err(ReportAssessmentError::NotCurrentFinding)
    );
    let historical_finding =
        test_value!(finding(&unmatched_key, CheckId::UnmatchedReservedDb, 31, 7,));
    let mut historical_builder = ViewBuilder::new();
    let empty_findings: [&Finding; 0] = [];
    let coverage = [ResourceCoverageEvidence::new(
        &unmatched_key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let links = [(&unmatched_key, SOURCE)];
    test_value!(historical_builder.add_section(SectionInput {
        id: "rds-waste",
        status: SectionStatus::Partial,
        findings: &[&historical_finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    }));
    test_value!(historical_builder.replace_section(SectionInput {
        id: "rds-waste",
        status: SectionStatus::Partial,
        findings: &empty_findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    }));
    let historical_view = historical_builder.finish();
    let historical_sections = historical_view.historical_sections();
    ensure_eq!(historical_sections.len(), 1);
    let historical = *historical_sections
        .first()
        .and_then(|section| section.findings().first())
        .ok_or_else(|| std::io::Error::other("historical finding missing"))?;
    let historical_row = BoundDeployedDb {
        finding: historical,
        deployed: test_value!(at(&rows, 0)).deployed,
    };
    ensure_eq!(
        assess_report(
            &historical_view,
            &[historical_row],
            &reservations,
            window(unmatched_hours, stopped_hours),
        ),
        Err(ReportAssessmentError::NotCurrentFinding)
    );
    let recovered_after_rejection = test_value!(assess_report(
        &view,
        &rows,
        &reservations,
        window(unmatched_hours, stopped_hours),
    ));
    ensure_eq!(recovered_after_rejection.items(), accepted.items());
    Ok(())
}

#[test]
fn public_policy_api_covers_threshold_duplicate_and_cleanup_edges()
-> Result<(), Box<dyn std::error::Error>> {
    let key = test_value!(resource("db-boundary"));
    let available = test_value!(deployed(&key, Lifecycle::Available));
    let stopped = test_value!(deployed(&key, Lifecycle::Stopped));
    let reservations = [reservation()];
    let unmatched_hours = test_value!(threshold(CheckId::UnmatchedReservedDb));
    let stopped_hours = test_value!(threshold(CheckId::StoppedRetainedCapacity));
    let accepted_unmatched = assess_deployed(
        &[available],
        &reservations,
        window(unmatched_hours, unmatched_hours),
    );
    let accepted_stopped = assess_deployed(
        &[stopped],
        &reservations,
        window(stopped_hours, stopped_hours),
    );
    ensure_eq!(accepted_unmatched.items.len(), 1);
    ensure_eq!(accepted_stopped.items.len(), 1);
    let unmatched_evidence = test_value!(at(&accepted_unmatched.items, 0)).evidence;
    let stopped_evidence = test_value!(at(&accepted_stopped.items, 0)).evidence;

    let exact_unmatched = assess(&[Input {
        check: CheckId::UnmatchedReservedDb,
        evidence: unmatched_evidence,
    }]);
    ensure_eq!(exact_unmatched.items.len(), 1);
    ensure_eq!(
        test_value!(at(&exact_unmatched.items, 0)).classification,
        Classification::Unpriced {
            reason: UnpricedReason::ReservationCommitmentNotAvoidable,
        }
    );
    let unmatched_below_hour = test_value!(adjacent_hour(unmatched_hours, -1));
    let unmatched_above_hour = test_value!(adjacent_hour(unmatched_hours, 1));
    let stopped_below_hour = test_value!(adjacent_hour(stopped_hours, -1));
    let stopped_above_hour = test_value!(adjacent_hour(stopped_hours, 1));
    let below_unmatched = Evidence {
        lookback_hours: Some(unmatched_below_hour),
        ..unmatched_evidence
    };
    ensure_eq!(
        classify(CheckId::UnmatchedReservedDb, below_unmatched),
        Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
    );
    let below_observed = Evidence {
        observed_hours: Some(unmatched_below_hour),
        ..unmatched_evidence
    };
    ensure_eq!(
        classify(CheckId::UnmatchedReservedDb, below_observed),
        Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
    );
    let above_unmatched = Evidence {
        lookback_hours: Some(unmatched_above_hour),
        ..unmatched_evidence
    };
    ensure_eq!(
        classify(CheckId::UnmatchedReservedDb, above_unmatched),
        Classification::Unpriced {
            reason: UnpricedReason::ReservationCommitmentNotAvoidable,
        }
    );

    for (observed_field, below) in [
        (
            0,
            Evidence {
                lookback_hours: Some(stopped_below_hour),
                ..stopped_evidence
            },
        ),
        (
            1,
            Evidence {
                observed_hours: Some(stopped_below_hour),
                ..stopped_evidence
            },
        ),
    ] {
        let result = classify(CheckId::StoppedRetainedCapacity, below);
        ensure_eq!(
            result,
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback),
            "stopped observation interval field {observed_field} below threshold"
        );
    }
    for above in [
        Evidence {
            lookback_hours: Some(stopped_above_hour),
            ..stopped_evidence
        },
        Evidence {
            observed_hours: Some(stopped_above_hour),
            ..stopped_evidence
        },
    ] {
        ensure_eq!(
            classify(CheckId::StoppedRetainedCapacity, above),
            Classification::Unpriced {
                reason: UnpricedReason::RetainedStoragePriceUnbound,
            }
        );
    }

    let exact_stopped = assess(&[Input {
        check: CheckId::StoppedRetainedCapacity,
        evidence: stopped_evidence,
    }]);
    ensure_eq!(exact_stopped.items.len(), 1);
    ensure_eq!(
        test_value!(at(&exact_stopped.items, 0)).classification,
        Classification::Unpriced {
            reason: UnpricedReason::RetainedStoragePriceUnbound,
        }
    );
    let below_stopped = Evidence {
        status_age_hours: Some(stopped_below_hour),
        ..stopped_evidence
    };
    ensure_eq!(
        classify(CheckId::StoppedRetainedCapacity, below_stopped),
        Classification::NotEligible
    );
    let below_stopped_fixture = assess(&[Input {
        check: CheckId::StoppedRetainedCapacity,
        evidence: below_stopped,
    }]);
    ensure!(below_stopped_fixture.items.is_empty());
    let below_stopped_report = assess(&[Input {
        check: CheckId::StoppedRetainedCapacity,
        evidence: below_stopped,
    }]);
    ensure!(below_stopped_report.items.is_empty());
    let above_stopped = Evidence {
        status_age_hours: Some(stopped_above_hour),
        ..stopped_evidence
    };
    ensure_eq!(
        classify(CheckId::StoppedRetainedCapacity, above_stopped),
        Classification::Unpriced {
            reason: UnpricedReason::RetainedStoragePriceUnbound,
        }
    );
    let active_stopped = Evidence {
        lifecycle: Lifecycle::Available,
        ..stopped_evidence
    };
    let equal_reservation = Evidence {
        reserved_units: Some(2),
        active_matching_units: Some(2),
        ..unmatched_evidence
    };
    ensure_eq!(
        classify(CheckId::UnmatchedReservedDb, equal_reservation),
        Classification::NotEligible
    );
    let equal_reservation_report = assess(&[Input {
        check: CheckId::UnmatchedReservedDb,
        evidence: equal_reservation,
    }]);
    ensure!(
        equal_reservation_report.items.is_empty(),
        "fully utilized reservation must not escape the public assessment boundary"
    );
    ensure_eq!(
        classify(CheckId::StoppedRetainedCapacity, active_stopped),
        Classification::NotEligible
    );
    let active_stopped_report = assess(&[Input {
        check: CheckId::StoppedRetainedCapacity,
        evidence: active_stopped,
    }]);
    ensure!(active_stopped_report.items.is_empty());

    let both = assess(&[
        Input {
            check: CheckId::UnmatchedReservedDb,
            evidence: unmatched_evidence,
        },
        Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: stopped_evidence,
        },
        Input {
            check: CheckId::UnmatchedReservedDb,
            evidence: unmatched_evidence,
        },
        Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: stopped_evidence,
        },
    ]);
    ensure_eq!(both.items.len(), 2);
    ensure_eq!(
        both.items
            .iter()
            .filter(|item| item.check == CheckId::UnmatchedReservedDb)
            .count(),
        1
    );
    ensure_eq!(
        both.items
            .iter()
            .filter(|item| item.check == CheckId::StoppedRetainedCapacity)
            .count(),
        1
    );
    ensure!(
        both.items
            .iter()
            .all(|item| item.subject == *key.digest().as_bytes())
    );

    let missing_observation = Evidence {
        lookback_hours: None,
        ..unmatched_evidence
    };
    let missing = assess(&[Input {
        check: CheckId::UnmatchedReservedDb,
        evidence: missing_observation,
    }]);
    ensure_eq!(
        test_value!(at(&missing.items, 0)).classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    let missing_scope = Evidence {
        scope_complete: false,
        deployed_scope: None,
        ..stopped_evidence
    };
    let missing_scope_result = assess(&[Input {
        check: CheckId::StoppedRetainedCapacity,
        evidence: missing_scope,
    }]);
    ensure_eq!(
        test_value!(at(&missing_scope_result.items, 0)).classification,
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    );
    ensure_eq!(
        test_value!(at(&missing_scope_result.items, 0)).cleanup_guidance,
        CleanupGuidance::Blocked
    );
    let missing_storage = Evidence {
        retained_storage_gib: None,
        ..stopped_evidence
    };
    let missing_storage_result = assess(&[Input {
        check: CheckId::StoppedRetainedCapacity,
        evidence: missing_storage,
    }]);
    ensure_eq!(
        test_value!(at(&missing_storage_result.items, 0)).classification,
        Classification::NotAssessed(NotAssessedReason::MissingStorageQuantity)
    );
    ensure_eq!(
        test_value!(at(&missing_storage_result.items, 0)).cleanup_guidance,
        CleanupGuidance::Blocked
    );
    let missing_reservation = Evidence {
        reserved_units: None,
        ..unmatched_evidence
    };
    let missing_reservation_result = assess(&[Input {
        check: CheckId::UnmatchedReservedDb,
        evidence: missing_reservation,
    }]);
    ensure_eq!(
        test_value!(at(&missing_reservation_result.items, 0)).classification,
        Classification::NotAssessed(NotAssessedReason::MissingReservationQuantity)
    );
    let recovered = assess(&[Input {
        check: CheckId::UnmatchedReservedDb,
        evidence: unmatched_evidence,
    }]);
    ensure_eq!(recovered.items, exact_unmatched.items);

    for (deletion_protected, backup_retention_blocks_deletion) in
        [(Some(true), Some(false)), (Some(false), Some(true))]
    {
        let guarded = Evidence {
            deletion_protected,
            backup_retention_blocks_deletion,
            ..stopped_evidence
        };
        let guarded_result = assess(&[Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: guarded,
        }]);
        ensure_eq!(guarded_result.items.len(), 1);
        ensure_eq!(
            test_value!(at(&guarded_result.items, 0)).classification,
            Classification::Unpriced {
                reason: UnpricedReason::RetainedStoragePriceUnbound,
            }
        );
        ensure_eq!(
            test_value!(at(&guarded_result.items, 0)).cleanup_guidance,
            CleanupGuidance::Blocked
        );
    }
    Ok(())
}
