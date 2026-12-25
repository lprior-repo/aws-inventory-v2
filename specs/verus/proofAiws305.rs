#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws305.rs"]
mod ws305;

use vstd::prelude::*;
use ws305::*;

verus! {

proof fn savings_need_an_unused_replica(check: CheckId, ev: BucketEvidence, monthly_cents: i128)
    requires
        classify_spec(check, ev, monthly_cents) is Priced,
    ensures
        check is UnusedReplicationDestination,
        ev.replication is Configured,
        ev.replication_scope is Some,
        ev.replication_scope->Some_0 is ReplicationOnly,
        ev.object_billing.access_log_coverage is Complete,
        ev.object_billing.consumer_count == Some(0i128),
        ev.object_billing.reads_90d == Some(0i128),
        ev.days_unused is Some && ev.days_unused->Some_0 >= 90,
        ev.destination_gib is Some && ev.destination_gib->Some_0 >= 0,
        !ev.cleanup_protected && !ev.retention_active,
        monthly_cents > 0,
{
}

proof fn transition_waste_needs_a_size_penalty(ev: BucketEvidence, monthly_cents: i128)
    requires
        classify_spec(CheckId::SmallObjectTransitionOverhead, ev, monthly_cents) is WasteWithoutSavings,
    ensures
        ev.transition_rule is Observed,
        ev.object_billing.small_object_count is Some,
        ev.object_billing.small_object_bytes is Some,
        ev.object_billing.minimum_billable_size_bytes is Some,
        ev.object_billing.small_object_count->Some_0
            * ev.object_billing.minimum_billable_size_bytes->Some_0
            > ev.object_billing.small_object_bytes->Some_0,
        ev.oldest_small_object_age_days is Some && ev.oldest_small_object_age_days->Some_0 >= 30,
        !ev.cleanup_protected && !ev.retention_active,
        monthly_cents >= 0,
{
}

proof fn the_transition_check_never_claims_savings(ev: BucketEvidence, monthly_cents: i128)
    ensures
        !(classify_spec(CheckId::SmallObjectTransitionOverhead, ev, monthly_cents) is Priced),
{
}

proof fn incomplete_logs_never_produce_a_replica_finding(ev: BucketEvidence, monthly_cents: i128)
    requires
        !(ev.object_billing.access_log_coverage is Complete)
            || ev.object_billing.consumer_count is None
            || ev.object_billing.reads_90d is None,
    ensures
        ({
            let outcome = classify_spec(CheckId::UnusedReplicationDestination, ev, monthly_cents);
            outcome is NotAssessed || outcome is NotEligible
        }),
{
}

proof fn the_replica_price_changes_only_the_amount(ev: BucketEvidence, first: i128, second: i128)
    requires
        classify_spec(CheckId::UnusedReplicationDestination, ev, first) is NoFinding,
    ensures
        classify_spec(CheckId::UnusedReplicationDestination, ev, first)
            == classify_spec(CheckId::UnusedReplicationDestination, ev, second),
{
}

fn small_objects(stored_bytes: Option<i128>) -> (ev: BucketEvidence)
    ensures
        ev.transition_rule is Observed,
        ev.oldest_small_object_age_days == Some(30i128),
        ev.destination_gib is None && ev.days_unused is None,
        !ev.cleanup_protected && !ev.retention_active,
        ev.object_billing.minimum_billable_size_bytes == Some(131_072i128),
        ev.object_billing.small_object_count == Some(1_000i128),
        ev.object_billing.small_object_bytes == stored_bytes,
        ev.object_billing.consumer_count is None && ev.object_billing.reads_90d is None,
{
    BucketEvidence {
        transition_rule: TransitionRule::Observed,
        oldest_small_object_age_days: Some(30),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: None,
        days_unused: None,
        object_billing: ObjectBillingEvidence {
            minimum_billable_size_bytes: Some(131_072),
            access_log_coverage: AccessLogCoverage::Missing,
            small_object_count: Some(1_000),
            small_object_bytes: stored_bytes,
            consumer_count: None,
            reads_90d: None,
        },
    }
}

fn contract_controls_for_small_objects() {
    let check = CheckId::SmallObjectTransitionOverhead;
    let waste = classify(check, small_objects(Some(32_768_000)), 1);
    assert(waste == Classification::WasteWithoutSavings { delta_cents: 1 });
    let guidance = cleanup_guidance(waste, check);
    assert(guidance == Some(Remediation::RemoveSmallObjectTransitionRule));

    let near_miss = classify(check, small_objects(Some(131_072_000)), 1);
    assert(near_miss == Classification::NoFinding(NoFindingReason::NoSmallObjectPenaltyAtThreshold));

    let unknown = classify(check, small_objects(None), 1);
    assert(unknown == Classification::NotAssessed(NotAssessedReason::MissingObjectSizeEvidence));
}

fn savings_amounts_are_exact_micros() {
    let one_cent = savings_micros(1);
    assert(one_cent == Some(10_000u64));
    let nothing = savings_micros(0);
    assert(nothing is None);
    let too_large = savings_micros(1_844_674_407_370_956);
    assert(too_large is None);
}

fn a_year_of_usage_is_normalized_to_thirty_days() {
    let numerator = monthly_usage_numerator(12_167);
    assert(numerator == Some(365_010i128));
    let overflow = monthly_usage_numerator(i128::MAX);
    assert(overflow is None);
}

fn main() {
}

} // verus!
