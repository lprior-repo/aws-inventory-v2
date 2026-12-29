#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::super::*;
use super::fixtures::{Mutation, base, fixture};
use proptest::{
    prelude::*,
    test_runner::{Config as ProptestConfig, RngSeed},
};

fn by_id<'a, 'b>(items: &'a [Assessment<'b>], id: PolicyId) -> Option<&'a Assessment<'b>> {
    items.iter().find(|item| item.id() == id)
}

fn savings(item: &Assessment<'_>) -> u64 {
    item.amount_micro_usd().into_iter().sum()
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: RngSeed::Fixed(0xA105_0001),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_report_deduplicates_supported_policy_evidence_independent_of_order(
        order in proptest::collection::vec(any::<bool>(), 0..16),
    ) {
        let ipam = base(PolicyId::UnassociatedIpamAllocationCost);
        let endpoint = base(PolicyId::OrphanedInterfaceEndpoint);
        let mut inputs = Vec::with_capacity(order.len().saturating_add(2));
        inputs.extend(order.into_iter().map(|endpoint_selected| {
            if endpoint_selected { endpoint } else { ipam }
        }));
        inputs.push(ipam);
        inputs.push(endpoint);
        let Ok(forward) = assess_report(&inputs) else {
            assert!(false, "generated observations produce a report");
            return Ok(());
        };
        inputs.reverse();
        let Ok(reverse) = assess_report(&inputs) else {
            assert!(false, "generated observations produce a report");
            return Ok(());
        };

        assert_eq!(forward.items(), reverse.items());
        assert_eq!(forward.items().len(), 2);
        assert_eq!(forward.priced_total_micro_usd(), 1_000_000);
        assert_eq!(forward.priced_items().count(), 1);
        assert!(matches!(
            by_id(forward.items(), PolicyId::UnassociatedIpamAllocationCost),
            Some(&Assessment::Match {
                evidence: Evidence { quantity, .. },
                remediation: Some(Remediation::ReviewAndReleaseIpamAllocation),
                decision: CostDecision::Unpriced {
                    reason: UnpricedReason::MissingPrice,
                },
                ..
            }) if quantity.value() == 1000
        ));
        assert!(matches!(
            by_id(forward.items(), PolicyId::OrphanedInterfaceEndpoint),
            Some(&Assessment::Match {
                remediation: Some(Remediation::ReviewAndDeleteOrphanedEndpoint),
                decision: CostDecision::Priced {
                    amount_micro_usd: 1_000_000,
                },
                ..
            })
        ));
    }
}

#[test]
fn public_consumer_repeats_unpriced_ipam_and_priced_endpoint_without_double_counting() {
    let mut ipam = base(PolicyId::UnassociatedIpamAllocationCost);
    ipam.prices.eni_hourly = None;
    let endpoint = base(PolicyId::OrphanedInterfaceEndpoint);
    let first = consume(&[ipam, endpoint]);
    assert_eq!(first.len(), 2);
    assert_eq!(
        by_id(&first, PolicyId::UnassociatedIpamAllocationCost).map(savings),
        Some(0)
    );
    assert_eq!(
        by_id(&first, PolicyId::OrphanedInterfaceEndpoint).map(savings),
        Some(1_000_000)
    );

    let repeated = consume(&[ipam, endpoint]);
    assert_eq!(repeated, first);
    let reordered = consume(&[endpoint, ipam]);
    assert_eq!(reordered, first);
    assert_eq!(first.iter().map(savings).sum::<u64>(), 1_000_000);
}

#[test]
fn public_report_publishes_priced_items_and_preserves_unpriced_native_outcomes() {
    let ipam = fixture(
        PolicyId::UnassociatedIpamAllocationCost,
        Mutation::PriceMissing,
    );
    let endpoint = base(PolicyId::OrphanedInterfaceEndpoint);
    let Ok(report) = assess_report(&[ipam, endpoint, endpoint]) else {
        assert!(false, "fixtures produce a report");
        return;
    };
    assert_eq!(report.items().len(), 2);
    assert_eq!(report.priced_total_micro_usd(), 1_000_000);
    assert_eq!(report.priced_items().count(), 1);
    assert!(matches!(
        by_id(report.items(), PolicyId::UnassociatedIpamAllocationCost),
        Some(Assessment::Match {
            remediation: Some(Remediation::ReviewAndReleaseIpamAllocation),
            decision: CostDecision::Unpriced {
                reason: UnpricedReason::MissingPrice
            },
            ..
        })
    ));
    assert_eq!(
        report
            .items()
            .iter()
            .filter(|item| item.id() == PolicyId::OrphanedInterfaceEndpoint)
            .count(),
        1
    );
}

#[test]
fn endpoint_public_boundary_suppresses_stale_success_after_rejection() {
    let valid = base(PolicyId::OrphanedInterfaceEndpoint);
    let Ok(accepted) = assess_report(&[valid]) else {
        assert!(false, "valid fixture produces a report");
        return;
    };
    assert_eq!(accepted.priced_total_micro_usd(), 1_000_000);

    for (rejected, is_active) in [
        (
            fixture(
                PolicyId::OrphanedInterfaceEndpoint,
                Mutation::MissingInterval,
            ),
            false,
        ),
        (
            fixture(
                PolicyId::OrphanedInterfaceEndpoint,
                Mutation::MissingDependencyScope,
            ),
            false,
        ),
        (
            fixture(
                PolicyId::OrphanedInterfaceEndpoint,
                Mutation::EndpointActive,
            ),
            true,
        ),
    ] {
        let Ok(after_success) = assess_report(&[valid, rejected]) else {
            assert!(false, "valid and rejected fixtures produce a report");
            return;
        };
        let Ok(reverse) = assess_report(&[rejected, valid]) else {
            assert!(false, "valid and rejected fixtures produce a report");
            return;
        };
        assert_eq!(after_success, reverse);
        assert_eq!(after_success.items().len(), 1);
        assert_eq!(after_success.priced_total_micro_usd(), 0);
        assert_eq!(after_success.priced_items().count(), 0);
        let Some(outcome) = after_success.items().first() else {
            assert!(false, "expected one endpoint outcome");
            continue;
        };
        assert_eq!(outcome.id(), PolicyId::OrphanedInterfaceEndpoint);
        assert_eq!(outcome.amount_micro_usd(), None);
        if is_active {
            assert!(matches!(
                outcome,
                Assessment::NoMatch {
                    reason: NoMatchReason::ActiveCounterexample,
                    ..
                }
            ));
        } else {
            assert!(matches!(
                outcome,
                Assessment::Unknown {
                    reason: UnknownReason::ConflictingEvidence,
                    ..
                }
            ));
        }
    }
}

#[test]
fn report_exclusions_never_offer_cleanup_guidance() {
    for mutation in [Mutation::Protected, Mutation::Retention] {
        let input = fixture(PolicyId::OrphanedInterfaceEndpoint, mutation);
        let Ok(report) = assess_report(&[input]) else {
            assert!(false, "fixture produces a report");
            return;
        };
        assert_eq!(report.priced_total_micro_usd(), 0);
        assert!(matches!(
            report.items().first(),
            Some(Assessment::Match {
                decision: CostDecision::Excluded { .. },
                remediation: None,
                ..
            })
        ));
    }
}

#[test]
fn native_resource_identity_keeps_cross_account_endpoints_distinct() {
    let mut first = base(PolicyId::OrphanedInterfaceEndpoint);
    first.resource_identity = Some(("111111111111", "us-east-1", "endpoint-1"));
    first.subject = Some("endpoint-1");
    if let Some(scope) = first.endpoint_scope.as_mut() {
        scope.account = "111111111111";
    }
    if let Some(quantity) = first.quantity.as_mut() {
        quantity.subject = "endpoint-1";
    }
    let mut second = first;
    second.resource_identity = Some(("222222222222", "us-east-1", "endpoint-1"));
    if let Some(scope) = second.endpoint_scope.as_mut() {
        scope.account = "222222222222";
    }

    let Ok(report) = assess_report(&[first, second]) else {
        assert!(false, "endpoint fixtures produce a report");
        return;
    };
    assert_eq!(report.items().len(), 2);
    assert_eq!(report.priced_items().count(), 2);
    assert_eq!(report.priced_total_micro_usd(), 2_000_000);
}

#[test]
fn endpoint_report_threshold_and_duplicate_evidence_publish_once() {
    let exact = base(PolicyId::OrphanedInterfaceEndpoint);
    let mut below = exact;
    below.subject = Some("endpoint-below");
    below.resource_identity = Some(("123456789012", "us-east-1", "endpoint-below"));
    if let Some(quantity) = below.quantity.as_mut() {
        quantity.subject = "endpoint-below";
    }
    if let Some(scope) = below.endpoint_scope.as_mut() {
        scope.subject = "endpoint-below";
        scope.evidence_reference = [2; 32];
    }
    if let Some(price) = below.prices.eni_hourly.as_mut() {
        price.micro_usd_per_unit_hour = 999_999;
    }
    let mut above = exact;
    above.subject = Some("endpoint-above");
    above.resource_identity = Some(("123456789012", "us-east-1", "endpoint-above"));
    if let Some(quantity) = above.quantity.as_mut() {
        quantity.subject = "endpoint-above";
    }
    if let Some(scope) = above.endpoint_scope.as_mut() {
        scope.subject = "endpoint-above";
        scope.evidence_reference = [3; 32];
    }
    if let Some(price) = above.prices.eni_hourly.as_mut() {
        price.micro_usd_per_unit_hour = 1_000_001;
    }

    let Ok(report) = assess_report(&[exact, exact, below, above]) else {
        assert!(false, "endpoint fixtures produce a report");
        return;
    };
    assert_eq!(report.items().len(), 3);
    assert_eq!(report.priced_total_micro_usd(), 2_000_001);
    assert_eq!(report.priced_items().count(), 2);
    let mut subjects = report.items().iter().map(Assessment::subject);
    assert_eq!(subjects.next(), Some(Some("endpoint-1")));
    assert_eq!(subjects.next(), Some(Some("endpoint-above")));
    assert_eq!(subjects.next(), Some(None));
    assert!(matches!(
        report.items().get(2),
        Some(Assessment::NoMatch {
            reason: NoMatchReason::BelowSavingsThreshold,
            ..
        })
    ));
    assert!(matches!(
        report
            .items()
            .iter()
            .find(|item| item.subject() == Some("endpoint-above")),
        Some(Assessment::Match {
            decision: CostDecision::Priced {
                amount_micro_usd: 1_000_001,
            },
            ..
        })
    ));
}

#[test]
fn public_consumer_deduplicates_exact_evidence_and_isolates_conflicts() {
    let mut ipam = base(PolicyId::UnassociatedIpamAllocationCost);
    ipam.prices.eni_hourly = None;
    let duplicates = consume(&[ipam, ipam]);
    assert_eq!(duplicates.len(), 1);
    assert_eq!(duplicates.first().map(savings), Some(0));

    let mut second_subject = ipam;
    second_subject.subject = Some("ipam-allocation-2");
    if let Some(quantity) = second_subject.quantity.as_mut() {
        quantity.subject = "ipam-allocation-2";
    }
    let per_subject = consume(&[ipam, second_subject, ipam, second_subject]);
    assert_eq!(per_subject.len(), 2);
    assert_eq!(
        per_subject
            .iter()
            .map(|item| item.subject())
            .collect::<Vec<_>>(),
        vec![Some("ipam-allocation-1"), Some("ipam-allocation-2")],
    );
    assert_eq!(per_subject.iter().map(savings).sum::<u64>(), 0);

    let mut conflict = ipam;
    conflict.inventory_scope = Some(InventoryScope::Incomplete);
    let forward = consume(&[ipam, conflict]);
    let reverse = consume(&[conflict, ipam]);
    assert_eq!(forward, reverse);
    assert_eq!(forward.len(), 1);
    assert!(matches!(
        forward.first(),
        Some(Assessment::Unknown {
            reason: UnknownReason::ConflictingEvidence,
            ..
        })
    ));
    assert_eq!(forward.first().map(savings), Some(0));
}

#[test]
fn public_consumer_uses_source_subject_for_unknown_ordering() {
    let mut kind_z = fixture(
        PolicyId::UnassociatedIpamAllocationCost,
        Mutation::MissingKind,
    );
    kind_z.subject = Some("z");
    let mut interval_a = fixture(
        PolicyId::UnassociatedIpamAllocationCost,
        Mutation::MissingInterval,
    );
    interval_a.subject = Some("a");

    let forward = consume(&[kind_z, interval_a]);
    let reverse = consume(&[interval_a, kind_z]);
    assert_eq!(forward, reverse);
    assert_eq!(forward.len(), 2);
    assert!(matches!(
        forward.first(),
        Some(Assessment::Unknown {
            reason: UnknownReason::MissingInterval,
            ..
        })
    ));
    assert!(matches!(
        forward.get(1),
        Some(Assessment::Unknown {
            reason: UnknownReason::MissingKind,
            ..
        })
    ));
}

#[test]
fn public_consumer_uses_source_subject_for_no_match_ordering() {
    let mut kind_z = fixture(
        PolicyId::UnassociatedIpamAllocationCost,
        Mutation::WrongKind,
    );
    kind_z.subject = Some("z");
    let mut source_a = fixture(
        PolicyId::UnassociatedIpamAllocationCost,
        Mutation::WrongSource,
    );
    source_a.subject = Some("a");

    let forward = consume(&[kind_z, source_a]);
    let reverse = consume(&[source_a, kind_z]);
    assert_eq!(forward, reverse);
    assert_eq!(forward.len(), 2);
    assert!(matches!(
        forward.first(),
        Some(Assessment::NoMatch {
            reason: NoMatchReason::WrongSource,
            ..
        })
    ));
    assert!(matches!(
        forward.get(1),
        Some(Assessment::NoMatch {
            reason: NoMatchReason::WrongKind,
            ..
        })
    ));
}

#[test]
fn public_consumer_uses_source_subject_across_assessment_variants() {
    let mut unknown_z = fixture(
        PolicyId::UnassociatedIpamAllocationCost,
        Mutation::MissingKind,
    );
    unknown_z.subject = Some("z");
    let mut no_match_a = fixture(
        PolicyId::UnassociatedIpamAllocationCost,
        Mutation::WrongKind,
    );
    no_match_a.subject = Some("a");

    let forward = consume(&[unknown_z, no_match_a]);
    let reverse = consume(&[no_match_a, unknown_z]);
    assert_eq!(forward, reverse);
    assert_eq!(forward.len(), 2);
    assert!(matches!(
        forward.first(),
        Some(Assessment::NoMatch {
            reason: NoMatchReason::WrongKind,
            ..
        })
    ));
    assert!(matches!(
        forward.get(1),
        Some(Assessment::Unknown {
            reason: UnknownReason::MissingKind,
            ..
        })
    ));
}

#[test]
fn invalid_price_intervals_are_unknown_and_do_not_poison_later_recovery() {
    let valid = base(PolicyId::OrphanedInterfaceEndpoint);
    let Some(interval) = valid.interval else {
        assert!(false, "valid fixture interval is present");
        return;
    };
    let mut expired = valid;
    if let Some(price) = expired.prices.eni_hourly.as_mut() {
        price.effective_end_ms = Some(interval.start_ms);
    } else {
        assert!(false, "expired fixture price is present");
        return;
    }
    let mut future = valid;
    if let Some(price) = future.prices.eni_hourly.as_mut() {
        price.queried_at_ms = interval.end_ms.saturating_add(1);
    } else {
        assert!(false, "fixture price is present");
    }

    for invalid in [expired, future] {
        let rejected = consume(&[invalid]);
        assert_eq!(rejected.len(), 1);
        assert!(matches!(
            rejected.first(),
            Some(Assessment::Unknown {
                reason: UnknownReason::InvalidPrice,
                ..
            })
        ));
        assert_eq!(rejected.first().map(savings), Some(0));

        let recovered = consume(&[valid]);
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered.first().map(savings), Some(1_000_000));
    }
}

#[test]
fn rejected_evidence_immediately_after_success_leaves_no_stale_result_and_recovery_is_clean() {
    let valid = base(PolicyId::OrphanedInterfaceEndpoint);
    let accepted = consume(&[valid]);
    assert_eq!(accepted.first().map(savings), Some(1_000_000));

    let rejected = fixture(
        PolicyId::OrphanedInterfaceEndpoint,
        Mutation::MissingInterval,
    );
    let removed_after_success = consume(&[valid, rejected]);
    let removed_before_success = consume(&[rejected, valid]);
    assert_eq!(removed_after_success, removed_before_success);
    assert_eq!(removed_after_success.len(), 1);
    assert!(matches!(
        removed_after_success.first(),
        Some(Assessment::Unknown {
            reason: UnknownReason::ConflictingEvidence,
            ..
        })
    ));
    assert_eq!(removed_after_success.first().map(savings), Some(0));
    assert_eq!(
        removed_after_success
            .first()
            .and_then(Assessment::amount_micro_usd),
        None
    );

    let unknown = consume(&[rejected]);
    assert_eq!(unknown.len(), 1);
    assert!(matches!(
        unknown.first(),
        Some(Assessment::Unknown {
            reason: UnknownReason::MissingInterval,
            ..
        })
    ));
    assert_eq!(unknown.first().map(savings), Some(0));
    assert_eq!(unknown.first().and_then(Assessment::amount_micro_usd), None);

    let active = fixture(
        PolicyId::OrphanedInterfaceEndpoint,
        Mutation::EndpointActive,
    );
    let no_match = consume(&[active]);
    assert!(matches!(
        no_match.first(),
        Some(Assessment::NoMatch {
            reason: NoMatchReason::ActiveCounterexample,
            ..
        })
    ));
    assert_eq!(no_match.first().map(savings), Some(0));

    let active_after_success = consume(&[valid, active]);
    let active_before_success = consume(&[active, valid]);
    assert_eq!(active_after_success, active_before_success);
    assert_eq!(active_after_success.len(), 1);
    assert!(matches!(
        active_after_success.first(),
        Some(Assessment::NoMatch {
            reason: NoMatchReason::ActiveCounterexample,
            ..
        })
    ));
    assert_eq!(active_after_success.first().map(savings), Some(0));
    assert_eq!(
        active_after_success
            .first()
            .and_then(Assessment::amount_micro_usd),
        None
    );

    let recovered = consume(&[valid]);
    assert_eq!(recovered, accepted);
}

#[test]
fn missing_subject_after_success_suppresses_unscoped_priced_publication() {
    let valid = base(PolicyId::UnassociatedIpamAllocationCost);
    let mut rejected = valid;
    rejected.subject = None;
    let forward = consume(&[valid, rejected]);
    let reverse = consume(&[rejected, valid]);
    assert_eq!(forward, reverse);
    assert_eq!(forward.len(), 1);
    assert!(matches!(
        forward.first(),
        Some(Assessment::Unknown {
            reason: UnknownReason::ConflictingEvidence,
            ..
        })
    ));
    assert_eq!(forward.first().map(savings), Some(0));
}

#[test]
fn public_consumer_distinguishes_unpriced_zero_and_cleanup_exclusions() {
    let unpriced = consume(&[fixture(
        PolicyId::OrphanedInterfaceEndpoint,
        Mutation::PriceMissing,
    )]);
    assert!(matches!(
        unpriced.first(),
        Some(Assessment::Match {
            remediation: Some(Remediation::ReviewAndDeleteOrphanedEndpoint),
            decision: CostDecision::Unpriced {
                reason: UnpricedReason::MissingPrice
            },
            ..
        })
    ));
    assert_eq!(unpriced.first().map(savings), Some(0));
    assert_eq!(
        unpriced.first().and_then(Assessment::amount_micro_usd),
        None
    );

    let zero = consume(&[fixture(
        PolicyId::OrphanedInterfaceEndpoint,
        Mutation::PriceZero,
    )]);
    assert!(matches!(
        zero.first(),
        Some(Assessment::Match {
            decision: CostDecision::CredibleZero,
            remediation: None,
            ..
        })
    ));
    assert_eq!(zero.first().map(savings), Some(0));
    assert_eq!(zero.first().and_then(Assessment::amount_micro_usd), Some(0));

    for (mutation, reason) in [
        (Mutation::Protected, ExclusionReason::Protected),
        (Mutation::Retention, ExclusionReason::Retention),
    ] {
        let excluded = consume(&[fixture(PolicyId::OrphanedInterfaceEndpoint, mutation)]);
        assert!(matches!(excluded.first(), Some(Assessment::Match {
            decision: CostDecision::Excluded { reason: actual },
            remediation: None,
            ..
        }) if *actual == reason));
        assert_eq!(excluded.first().map(savings), Some(0));
    }
}

#[test]
fn public_consumer_rejects_quantity_subject_mismatch_as_unknown() {
    let observation = fixture(
        PolicyId::OrphanedInterfaceEndpoint,
        Mutation::QuantityWrongSubject,
    );
    let result = consume(&[observation]);
    assert!(matches!(
        result.first(),
        Some(Assessment::Unknown {
            reason: UnknownReason::QuantitySubjectMismatch,
            ..
        })
    ));
    assert_eq!(result.first().map(savings), Some(0));
}

#[test]
fn public_consumer_deduplicates_missing_subjects_and_orders_unknowns() {
    let mut missing_subject = base(PolicyId::UnassociatedIpamAllocationCost);
    missing_subject.subject = None;
    let mut also_missing_interval = missing_subject;
    also_missing_interval.interval = None;
    let duplicates = consume(&[missing_subject, also_missing_interval]);
    assert_eq!(duplicates.len(), 1);
    assert!(matches!(
        duplicates.first(),
        Some(Assessment::Unknown {
            reason: UnknownReason::MissingSubject,
            ..
        })
    ));

    let mut missing_interval = base(PolicyId::UnassociatedIpamAllocationCost);
    missing_interval.subject = Some("endpoint-b");
    missing_interval.interval = None;
    let mut missing_scope = base(PolicyId::UnassociatedIpamAllocationCost);
    missing_scope.subject = Some("endpoint-a");
    missing_scope.inventory_scope = None;
    let forward = consume(&[missing_interval, missing_scope]);
    let reverse = consume(&[missing_scope, missing_interval]);
    assert_eq!(forward, reverse);
    assert_eq!(forward.len(), 2);
    assert!(forward.iter().all(|item| savings(item) == 0));
}

#[test]
fn public_consumer_orders_mixed_outcomes_by_subject_before_variant() {
    let mut priced = base(PolicyId::UnassociatedIpamAllocationCost);
    priced.subject = Some("z");
    if let Some(quantity) = priced.quantity.as_mut() {
        quantity.subject = "z";
    } else {
        assert!(false, "priced fixture quantity is present");
        return;
    }
    let mut unknown = base(PolicyId::UnassociatedIpamAllocationCost);
    unknown.subject = Some("a");
    if let Some(quantity) = unknown.quantity.as_mut() {
        quantity.subject = "a";
    } else {
        assert!(false, "unknown fixture quantity is present");
        return;
    }
    unknown.kind = None;
    let forward = consume(&[priced, unknown]);
    let reverse = consume(&[unknown, priced]);
    assert_eq!(forward, reverse);
    assert_eq!(forward.len(), 2);
    assert!(matches!(
        forward.first(),
        Some(Assessment::Unknown {
            reason: UnknownReason::MissingKind,
            ..
        })
    ));
    assert!(matches!(forward.get(1), Some(Assessment::Match { .. })));
    assert_eq!(forward.get(1).and_then(Assessment::subject), Some("z"));
}

#[test]
fn public_consumer_treats_empty_subject_as_unscoped_for_conflicts() {
    let priced = base(PolicyId::UnassociatedIpamAllocationCost);
    let mut empty = priced;
    empty.subject = Some("");
    let forward = consume(&[priced, empty]);
    let reverse = consume(&[empty, priced]);
    assert_eq!(forward, reverse);
    assert_eq!(forward.len(), 1);
    assert!(matches!(
        forward.first(),
        Some(Assessment::Unknown {
            reason: UnknownReason::ConflictingEvidence,
            ..
        })
    ));
    assert_eq!(forward.first().map(savings), Some(0));
    let alone = consume(&[empty]);
    assert!(matches!(
        alone.first(),
        Some(Assessment::Unknown {
            reason: UnknownReason::MissingSubject,
            ..
        })
    ));
}

#[test]
fn missing_subject_alone_is_assessed_as_its_own_outcome() {
    let mut missing = base(PolicyId::OrphanedInterfaceEndpoint);
    missing.subject = None;
    assert_eq!(consume(&[missing]), vec![assess(missing)]);
}

#[test]
fn repeated_missing_subject_is_published_once() {
    let mut missing = base(PolicyId::OrphanedInterfaceEndpoint);
    missing.subject = None;
    assert_eq!(consume(&[missing, missing]), vec![assess(missing)]);
}

#[test]
fn missing_subject_beside_scoped_evidence_is_conflicting_in_both_orders() {
    let valid = base(PolicyId::OrphanedInterfaceEndpoint);
    let mut missing = valid;
    missing.subject = None;
    let forward = consume(&[valid, missing]);
    let reverse = consume(&[missing, valid]);
    assert_eq!(forward, reverse);
    assert_eq!(
        forward,
        vec![Assessment::Unknown {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: UnknownReason::ConflictingEvidence,
        }]
    );
}

#[test]
fn differing_price_component_is_conflicting_evidence_in_both_orders() {
    let first = base(PolicyId::OrphanedInterfaceEndpoint);
    let mut second = first;
    if let Some(price) = second.prices.eni_hourly.as_mut() {
        price.micro_usd_per_unit_hour = 2_000_000;
    }
    let forward = consume(&[first, second]);
    let reverse = consume(&[second, first]);
    assert_eq!(forward, reverse);
    assert_eq!(
        forward,
        vec![Assessment::Unknown {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: UnknownReason::ConflictingEvidence,
        }]
    );
}

#[test]
fn consumed_batch_output_is_invariant_under_permutation() {
    let ipam = base(PolicyId::UnassociatedIpamAllocationCost);
    let endpoint = base(PolicyId::OrphanedInterfaceEndpoint);
    let mut conflict = endpoint;
    conflict.inventory_scope = Some(InventoryScope::Incomplete);
    let mut missing = endpoint;
    missing.subject = None;
    let batch = [endpoint, conflict, missing, ipam];
    let expected = consume(&batch);
    let indices = [0_usize, 1, 2, 3];
    for first in indices {
        for second in indices {
            for third in indices {
                for fourth in indices {
                    let order = [first, second, third, fourth];
                    let mut sorted = order;
                    sorted.sort_unstable();
                    if sorted != indices {
                        continue;
                    }
                    let permuted: Vec<_> = order
                        .iter()
                        .filter_map(|&index| batch.get(index).copied())
                        .collect();
                    assert_eq!(consume(&permuted), expected, "order {order:?}");
                }
            }
        }
    }
}
