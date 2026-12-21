use super::super::*;
use super::fixtures::{Mutation, base, fixture};

fn by_id<'a, 'b>(items: &'a [Assessment<'b>], id: PolicyId) -> &'a Assessment<'b> {
    items
        .iter()
        .find(|item| item.id() == id)
        .expect("requested policy result")
}

fn savings(item: &Assessment<'_>) -> u64 {
    item.amount_micro_usd().unwrap_or(0)
}

#[test]
fn public_consumer_repeats_both_priced_results_without_double_counting() {
    let ipam = base(PolicyId::UnassociatedIpamAllocationCost);
    let endpoint = base(PolicyId::OrphanedInterfaceEndpoint);
    let first = consume(&[ipam, endpoint]);
    assert_eq!(first.len(), 2);
    assert_eq!(
        savings(by_id(&first, PolicyId::UnassociatedIpamAllocationCost)),
        1_000_000
    );
    assert_eq!(
        savings(by_id(&first, PolicyId::OrphanedInterfaceEndpoint)),
        1_000_000
    );

    let repeated = consume(&[ipam, endpoint]);
    assert_eq!(repeated, first);
    let reordered = consume(&[endpoint, ipam]);
    assert_eq!(reordered, first);
    assert_eq!(first.iter().map(savings).sum::<u64>(), 2_000_000);
}

#[test]
fn public_consumer_deduplicates_exact_evidence_and_isolates_conflicts() {
    let ipam = base(PolicyId::UnassociatedIpamAllocationCost);
    let duplicates = consume(&[ipam, ipam]);
    assert_eq!(duplicates.len(), 1);
    assert_eq!(savings(&duplicates[0]), 1_000_000);

    let mut second_subject = ipam;
    second_subject.subject = Some("ipam-allocation-2");
    second_subject.quantity.as_mut().expect("quantity").subject = "ipam-allocation-2";
    let per_subject = consume(&[ipam, second_subject, ipam, second_subject]);
    assert_eq!(per_subject.len(), 2);
    assert_eq!(
        per_subject
            .iter()
            .map(|item| item.subject())
            .collect::<Vec<_>>(),
        vec![Some("ipam-allocation-1"), Some("ipam-allocation-2")],
    );
    assert_eq!(per_subject.iter().map(savings).sum::<u64>(), 2_000_000);

    let mut conflict = ipam;
    conflict.price = Some(PriceQuote {
        micro_usd_per_unit_hour: 2_000,
        unit: Unit::Address,
        source: PriceSource::AwsPricing,
        queried_at_ms: 0,
        effective_start_ms: 0,
        effective_end_ms: None,
        partition_code: 0,
        region_bytes: price_region_bytes("us-east-1").unwrap(),
        region_len: 9,
    });
    let forward = consume(&[ipam, conflict]);
    let reverse = consume(&[conflict, ipam]);
    assert_eq!(forward, reverse);
    assert_eq!(forward.len(), 1);
    assert!(matches!(
        forward[0],
        Assessment::Unknown {
            reason: UnknownReason::ConflictingEvidence,
            ..
        }
    ));
    assert_eq!(savings(&forward[0]), 0);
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
        forward[0],
        Assessment::Unknown {
            reason: UnknownReason::MissingInterval,
            ..
        }
    ));
    assert!(matches!(
        forward[1],
        Assessment::Unknown {
            reason: UnknownReason::MissingKind,
            ..
        }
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
        forward[0],
        Assessment::NoMatch {
            reason: NoMatchReason::WrongSource,
            ..
        }
    ));
    assert!(matches!(
        forward[1],
        Assessment::NoMatch {
            reason: NoMatchReason::WrongKind,
            ..
        }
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
        forward[0],
        Assessment::NoMatch {
            reason: NoMatchReason::WrongKind,
            ..
        }
    ));
    assert!(matches!(
        forward[1],
        Assessment::Unknown {
            reason: UnknownReason::MissingKind,
            ..
        }
    ));
}

#[test]
fn invalid_price_intervals_are_unknown_and_do_not_poison_later_recovery() {
    let valid = base(PolicyId::OrphanedInterfaceEndpoint);
    let interval = valid.interval.expect("interval");
    let mut expired = valid;
    expired.price.as_mut().expect("price").effective_end_ms = Some(interval.start_ms);
    let mut future = valid;
    future.price.as_mut().expect("price").queried_at_ms = interval.end_ms + 1;

    for invalid in [expired, future] {
        let rejected = consume(&[invalid]);
        assert_eq!(rejected.len(), 1);
        assert!(matches!(
            rejected[0],
            Assessment::Unknown {
                reason: UnknownReason::InvalidPrice,
                ..
            }
        ));
        assert_eq!(savings(&rejected[0]), 0);

        let recovered = consume(&[valid]);
        assert_eq!(recovered.len(), 1);
        assert_eq!(savings(&recovered[0]), 1_000_000);
    }
}

#[test]
fn rejected_evidence_immediately_after_success_leaves_no_stale_result_and_recovery_is_clean() {
    let valid = base(PolicyId::UnassociatedIpamAllocationCost);
    let accepted = consume(&[valid]);
    assert_eq!(savings(&accepted[0]), 1_000_000);

    let rejected = fixture(
        PolicyId::UnassociatedIpamAllocationCost,
        Mutation::MissingInterval,
    );
    let removed_after_success = consume(&[valid, rejected]);
    let removed_before_success = consume(&[rejected, valid]);
    assert_eq!(removed_after_success, removed_before_success);
    assert_eq!(removed_after_success.len(), 1);
    assert!(matches!(
        removed_after_success[0],
        Assessment::Unknown {
            reason: UnknownReason::ConflictingEvidence,
            ..
        }
    ));
    assert_eq!(savings(&removed_after_success[0]), 0);
    assert_eq!(removed_after_success[0].amount_micro_usd(), None);

    let unknown = consume(&[rejected]);
    assert_eq!(unknown.len(), 1);
    assert!(matches!(
        unknown[0],
        Assessment::Unknown {
            reason: UnknownReason::MissingInterval,
            ..
        }
    ));
    assert_eq!(savings(&unknown[0]), 0);
    assert_eq!(unknown[0].amount_micro_usd(), None);

    let active = fixture(
        PolicyId::UnassociatedIpamAllocationCost,
        Mutation::ActiveFlag,
    );
    let no_match = consume(&[active]);
    assert!(matches!(
        no_match[0],
        Assessment::NoMatch {
            reason: NoMatchReason::ActiveCounterexample,
            ..
        }
    ));
    assert_eq!(savings(&no_match[0]), 0);

    let active_after_success = consume(&[valid, active]);
    let active_before_success = consume(&[active, valid]);
    assert_eq!(active_after_success, active_before_success);
    assert_eq!(active_after_success.len(), 1);
    assert!(matches!(
        active_after_success[0],
        Assessment::NoMatch {
            reason: NoMatchReason::ActiveCounterexample,
            ..
        }
    ));
    assert_eq!(savings(&active_after_success[0]), 0);
    assert_eq!(active_after_success[0].amount_micro_usd(), None);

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
        forward[0],
        Assessment::Unknown {
            reason: UnknownReason::ConflictingEvidence,
            ..
        }
    ));
    assert_eq!(savings(&forward[0]), 0);
}

#[test]
fn public_consumer_distinguishes_unpriced_zero_and_cleanup_exclusions() {
    let unpriced = consume(&[fixture(
        PolicyId::OrphanedInterfaceEndpoint,
        Mutation::PriceMissing,
    )]);
    assert!(matches!(
        unpriced[0],
        Assessment::Match {
            decision: CostDecision::Unpriced {
                reason: UnpricedReason::MissingPrice
            },
            ..
        }
    ));
    assert_eq!(savings(&unpriced[0]), 0);
    assert_eq!(unpriced[0].amount_micro_usd(), None);

    let zero = consume(&[fixture(
        PolicyId::OrphanedInterfaceEndpoint,
        Mutation::PriceZero,
    )]);
    assert!(matches!(
        zero[0],
        Assessment::Match {
            decision: CostDecision::CredibleZero,
            remediation: None,
            ..
        }
    ));
    assert_eq!(savings(&zero[0]), 0);
    assert_eq!(zero[0].amount_micro_usd(), Some(0));

    for (mutation, reason) in [
        (Mutation::Protected, ExclusionReason::Protected),
        (Mutation::Retention, ExclusionReason::Retention),
    ] {
        let excluded = consume(&[fixture(PolicyId::OrphanedInterfaceEndpoint, mutation)]);
        assert!(matches!(excluded[0], Assessment::Match {
            decision: CostDecision::Excluded { reason: actual },
            remediation: None,
            ..
        } if actual == reason));
        assert_eq!(savings(&excluded[0]), 0);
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
        result[0],
        Assessment::Unknown {
            reason: UnknownReason::QuantitySubjectMismatch,
            ..
        }
    ));
    assert_eq!(savings(&result[0]), 0);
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
        duplicates[0],
        Assessment::Unknown {
            reason: UnknownReason::MissingSubject,
            ..
        }
    ));

    let mut missing_interval = base(PolicyId::UnassociatedIpamAllocationCost);
    missing_interval.subject = Some("endpoint-b");
    missing_interval.interval = None;
    let mut missing_scope = base(PolicyId::UnassociatedIpamAllocationCost);
    missing_scope.subject = Some("endpoint-a");
    missing_scope.dependency_scope_complete = None;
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
    priced.quantity.as_mut().expect("quantity").subject = "z";
    let mut unknown = base(PolicyId::UnassociatedIpamAllocationCost);
    unknown.subject = Some("a");
    unknown.quantity.as_mut().expect("quantity").subject = "a";
    unknown.kind = None;
    let forward = consume(&[priced, unknown]);
    let reverse = consume(&[unknown, priced]);
    assert_eq!(forward, reverse);
    assert_eq!(forward.len(), 2);
    assert!(matches!(
        forward[0],
        Assessment::Unknown {
            reason: UnknownReason::MissingKind,
            ..
        }
    ));
    assert!(matches!(forward[1], Assessment::Match { .. }));
    assert_eq!(forward[1].subject(), Some("z"));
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
        forward[0],
        Assessment::Unknown {
            reason: UnknownReason::ConflictingEvidence,
            ..
        }
    ));
    assert_eq!(savings(&forward[0]), 0);
    let alone = consume(&[empty]);
    assert!(matches!(
        alone[0],
        Assessment::Unknown {
            reason: UnknownReason::MissingSubject,
            ..
        }
    ));
}
