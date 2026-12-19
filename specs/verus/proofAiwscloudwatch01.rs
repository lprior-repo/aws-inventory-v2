#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcloudwatch01.rs"]
mod wcloudwatch01;

use vstd::prelude::*;
use wcloudwatch01::*;

verus! {
    pub open spec fn log_group(
        retention: Option<i128>,
        days_ago: Option<i128>,
        gib: i128,
    ) -> LogGroupEvidence {
        LogGroupEvidence {
            resource_kind: ResourceKind::LogGroup,
            retention_in_days: retention,
            last_ingestion_days_ago: days_ago,
            storage_gib: gib,
        }
    }

    pub open spec fn log_stream(gib: i128) -> LogGroupEvidence {
        LogGroupEvidence {
            resource_kind: ResourceKind::LogStream,
            retention_in_days: None,
            last_ingestion_days_ago: Some(0i128),
            storage_gib: gib,
        }
    }

    /// Deployed infinite-retention example: indefinite retention (AWS reports
    /// no retentionInDays), 100 GiB @2/GiB-month = 200 >= 100 threshold =>
    /// Priced(200), the infinite-log-retention ID only.
    fn witness_infinite_priced() {
        assert(classify(
            CheckId::InfiniteLogRetention,
            log_group(None, Some(5i128), 100),
            policy_default(),
            rates_all(),
        ) == Classification::Priced { monthly_savings: 200 });
    }

    /// Deployed stale-billed-storage example: finite retention 365 (keeps the
    /// infinite check out), last ingestion 200 days ago > 90-day lookback,
    /// 100 GiB @2 = 200 >= 100 => Priced(200), the stale ID only.
    fn witness_stale_priced() {
        assert(classify(
            CheckId::StaleBilledStorage,
            log_group(Some(365i128), Some(200i128), 100),
            policy_default(),
            rates_all(),
        ) == Classification::Priced { monthly_savings: 200 });
    }

    /// Removing a required field (the unresolved per-GiB rate) makes the
    /// infinite check NotAssessed(MissingRate) — no savings claimed.
    fn witness_missing_rate_not_assessed() {
        let rates = LogRates { storage_per_gib_month: None };
        assert(classify(
            CheckId::InfiniteLogRetention,
            log_group(None, Some(5i128), 100),
            policy_default(),
            rates,
        ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
    }

    /// Removing the observation interval (no proven last-ingestion timestamp)
    /// makes the stale check NotAssessed(MissingObservation) — no savings.
    fn witness_missing_observation_not_assessed() {
        assert(classify(
            CheckId::StaleBilledStorage,
            log_group(Some(365i128), None, 100),
            policy_default(),
            rates_all(),
        ) == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    }

    /// Active counterexample: last ingestion exactly at the lookback boundary
    /// is still active => NotEligible for the stale check, no fabricated match.
    fn witness_active_group_not_eligible() {
        assert(classify(
            CheckId::StaleBilledStorage,
            log_group(Some(365i128), Some(90i128), 100),
            policy_default(),
            rates_all(),
        ) == Classification::NotEligible);
    }

    /// Isolation counterexample: finite retention does not match the infinite
    /// retention check.
    fn witness_finite_retention_not_eligible() {
        assert(classify(
            CheckId::InfiniteLogRetention,
            log_group(Some(30i128), Some(5i128), 100),
            policy_default(),
            rates_all(),
        ) == Classification::NotEligible);
    }

    /// Resource-kind counterexample: a log stream is not a log group =>
    /// NotEligible for both checks.
    fn witness_wrong_resource_kind_not_eligible() {
        assert(classify(
            CheckId::InfiniteLogRetention,
            log_stream(100),
            policy_default(),
            rates_all(),
        ) == Classification::NotEligible);
        assert(classify(
            CheckId::StaleBilledStorage,
            log_stream(100),
            policy_default(),
            rates_all(),
        ) == Classification::NotEligible);
    }

    /// Core either-side invariant, proven symbolically for every cost/threshold
    /// pair: Priced iff positive cost >= threshold and savings == cost.
    fn witness_threshold_either_side_symbolic() {
        assert(forall|cost: int, threshold: int| either_side(cost, threshold));
    }

    /// Boundary exactness on concrete values: == flags, one below does not,
    /// one above flags.
    fn witness_threshold_boundary() {
        assert(threshold_classification(100, 100) == Classification::Priced { monthly_savings: 100 });
        assert(threshold_classification(99, 100) == Classification::BelowThreshold { monthly_cost: 99 });
        assert(threshold_classification(101, 100) == Classification::Priced { monthly_savings: 101 });
    }

    /// A non-positive threshold never turns a zero cost into a savings claim.
    fn witness_zero_cost_not_priced() {
        assert(threshold_classification(0, 100) == Classification::BelowThreshold { monthly_cost: 0 });
        assert(threshold_classification(-5, -10) == Classification::BelowThreshold { monthly_cost: -5 });
    }

    /// Negative proven storage is InvalidQuantity, never a priced delta.
    fn witness_negative_storage_invalid() {
        assert(classify(
            CheckId::InfiniteLogRetention,
            log_group(None, Some(5i128), -5i128),
            policy_default(),
            rates_all(),
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    }

    fn main() {}
}