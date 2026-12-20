#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wrds05.rs"]
mod wrds05;

use vstd::prelude::*;
use wrds05::*;

verus! {
    fn throughput_db(provisioned: Option<i128>, observed: Option<i128>, hours: Option<i128>, scope: bool) -> (db: DbEvidence)
        ensures db.db_kind == DbKind::ProvisionedThroughput,
            db.allocated_gib == 1000,
            db.provisioned_throughput_mbps == provisioned,
            db.observed_peak_throughput_mbps == observed,
            db.lookback_hours == hours,
            db.dependency_scope_proven == scope,
    {
        DbEvidence { db_kind: DbKind::ProvisionedThroughput, allocated_gib: 1000,
            provisioned_throughput_mbps: provisioned, observed_peak_throughput_mbps: observed,
            observed_peak_utilization_percent: None, dependency_scope_proven: scope, lookback_hours: hours }
    }

    fn storage_db(allocated: i128, peak: Option<i128>, hours: Option<i128>, scope: bool) -> (db: DbEvidence)
        ensures db.db_kind == DbKind::GeneralPurpose, db.allocated_gib == allocated,
            db.observed_peak_utilization_percent == peak, db.lookback_hours == hours,
            db.dependency_scope_proven == scope,
    {
        DbEvidence { db_kind: DbKind::GeneralPurpose, allocated_gib: allocated,
            provisioned_throughput_mbps: None, observed_peak_throughput_mbps: None,
            observed_peak_utilization_percent: peak, dependency_scope_proven: scope, lookback_hours: hours }
    }

    fn rates() -> Rates { rates_all() }


    /// Fields consumed by the production resolver before it can construct a
    /// RateAuthority. This proof models that typed resolver result contract.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct IndexedAuthority {
        monthly_micros: i128,
        aws_partition: bool,
        region_matches_resource: bool,
        rds_service_dimension: bool,
        sku_and_dimension_match: bool,
        usd_currency: bool,
        component_unit_matches: bool,
        query_inside_effective_interval: bool,
        source_covers_query_date: bool,
    }

    open spec fn indexed_authority_is_usable(authority: IndexedAuthority) -> bool {
        authority.monthly_micros >= 0 && authority.aws_partition
            && authority.region_matches_resource && authority.rds_service_dimension
            && authority.sku_and_dimension_match && authority.usd_currency
            && authority.component_unit_matches && authority.query_inside_effective_interval
            && authority.source_covers_query_date
    }

    fn rates_from_indexed_authority(authority: Option<IndexedAuthority>) -> (rates: Rates)
        ensures rates.throughput_per_mbps_month == match authority {
            Some(value) => if indexed_authority_is_usable(value) { Some(value.monthly_micros) } else { None },
            None => None,
        }, rates.storage_per_gib_month == None,
    {
        let throughput_per_mbps_month = match authority {
            Some(value) => if indexed_authority_is_usable(value) {
                Some(value.monthly_micros)
            } else { None },
            None => None,
        };
        Rates { storage_per_gib_month: None, throughput_per_mbps_month }
    }

    proof fn witness_indexed_component_authority_controls_classifier_rate() {
        let evidence = throughput_db(Some(500), Some(0), Some(720), true);
        let incomplete = IndexedAuthority {
            monthly_micros: 2, aws_partition: true, region_matches_resource: true,
            rds_service_dimension: true, sku_and_dimension_match: true, usd_currency: true,
            component_unit_matches: true, query_inside_effective_interval: false,
            source_covers_query_date: true,
        };
        let absent = classify(
            CheckId::ExcessThroughput, evidence,
            rates_from_indexed_authority(Some(incomplete)), 100,
        );
        assert(absent == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
        let valid = IndexedAuthority { query_inside_effective_interval: true, ..incomplete };
        let indexed = classify(
            CheckId::ExcessThroughput, evidence,
            rates_from_indexed_authority(Some(valid)), 100,
        );
        assert(indexed == Classification::Priced { monthly_savings: 984 });
    }

    /// Recovery linkage is conditional on a preceding adverse result: 719h is
    /// not priceable, while the same scoped evidence at the 720h bound is.
    proof fn witness_adverse_interval_then_recovery() {
        let adverse = classify(
            CheckId::ExcessThroughput,
            throughput_db(Some(500), Some(0), Some(719), true), rates_all(), 100,
        );
        assert(adverse == Classification::NotAssessed(NotAssessedReason::InsufficientLookback));
        let recovered = classify(
            CheckId::ExcessThroughput,
            throughput_db(Some(500), Some(0), Some(720), true), rates_all(), 100,
        );
        assert(recovered == Classification::Priced { monthly_savings: 984 });
    }

    /// Price-rate proof bridge: classifier outputs consume typed nonnegative
    /// per-unit amounts; production rate authority is constructed only in the
    /// Cargo caller through PriceIndex resolution (not this Verus fixture).
    proof fn witness_missing_proven_rate_cannot_be_priced() {
        let missing = classify(CheckId::UnderusedStorage,
            storage_db(400, Some(5), Some(720), true), rates_none(), 100);
        assert(missing == Classification::NotAssessed(NotAssessedReason::MissingStorageRate));
    }

    /// Price authority and report claim remain linked: missing storage authority
    /// is a no-savings state even with otherwise sufficient evidence.
    proof fn witness_missing_throughput_authority_cannot_be_priced() {
        let missing = classify(CheckId::ExcessThroughput,
            throughput_db(Some(500), Some(0), Some(720), true), rates_none(), 100);
        assert(missing == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate));
    }

    /// io1/io2 deployed evidence: 500 provisioned MB/s, no more than 8 MB/s demand,
    /// 720-hour scoped lookback; only the excess-throughput rule prices 984 monthly units.
    fn witness_excess_throughput_deployed() {
        let db = throughput_db(Some(500), Some(0), Some(720), true);
        assert(classify(CheckId::ExcessThroughput, db, rates_all(), 100)
            == Classification::Priced { monthly_savings: 984 });
        assert(classify(CheckId::UnderusedStorage, db, rates_all(), 100) == Classification::NotEligible);
    }

    /// gp2 deployed evidence: 400 GiB with 5% peak demand and 20 GiB headroom;
    /// only the underused-storage rule prices 300 monthly units.
    fn witness_underused_storage_deployed() {
        let db = storage_db(400, Some(5), Some(720), true);
        assert(classify(CheckId::UnderusedStorage, db, rates_all(), 100)
            == Classification::Priced { monthly_savings: 300 });
        assert(classify(CheckId::ExcessThroughput, db, rates_all(), 100) == Classification::NotEligible);
    }

    fn witness_storage_at_ten_percent_not_eligible() {
        assert(classify(CheckId::UnderusedStorage,
            storage_db(400, Some(10), Some(720), true), rates_all(), 0)
            == Classification::NotEligible);
    }

    fn witness_missing_throughput_observation_is_unknown() {
        assert(classify(CheckId::ExcessThroughput,
            throughput_db(Some(500), None, Some(720), true), rates_all(), 1)
            == Classification::NotAssessed(NotAssessedReason::MissingThroughputObservation));
    }

    fn witness_missing_scope_and_short_interval_are_unknown() {
        assert(classify(CheckId::UnderusedStorage,
            storage_db(400, Some(5), Some(720), false), rates_all(), 1)
            == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
        assert(classify(CheckId::ExcessThroughput,
            throughput_db(Some(500), Some(0), Some(719), true), rates_all(), 1)
            == Classification::NotAssessed(NotAssessedReason::InsufficientLookback));
    }

    fn witness_excess_equals_floor_is_not_savings() {
        assert(classify(CheckId::ExcessThroughput,
            throughput_db(Some(8), Some(0), Some(720), true), rates_all(), 0)
            == Classification::NotEligible);
    }

    fn witness_observed_use_counterexample_is_ineligible() {
        assert(classify(CheckId::ExcessThroughput,
            throughput_db(Some(500), Some(9), Some(720), true), rates_all(), 0)
            == Classification::NotEligible);
    }

    fn witness_zero_excess_not_eligible() {
        assert(classify(CheckId::ExcessThroughput,
            throughput_db(Some(8), Some(8), Some(720), true), rates_all(), 0)
            == Classification::NotEligible);
        assert(classify(CheckId::ExcessThroughput,
            throughput_db(Some(5), Some(6), Some(720), true), rates_all(), 0)
            == Classification::NotEligible);
    }

    fn witness_active_counterexample_and_threshold_boundary() {
        assert(classify(CheckId::ExcessThroughput,
            throughput_db(Some(500), Some(600), Some(720), true), rates_all(), 0)
            == Classification::NotEligible);
        assert(classify(CheckId::ExcessThroughput,
            throughput_db(Some(7), Some(0), Some(720), true), rates_all(), 0)
            == Classification::NotEligible);
        assert(classify(CheckId::UnderusedStorage,
            storage_db(400, Some(10), Some(720), true), rates_all(), 0)
            == Classification::NotEligible);
        assert(threshold_classification(100, 100)
            == Classification::Priced { monthly_savings: 100 });
        assert(threshold_classification(99, 100) == Classification::BelowThreshold { delta: 99 });
    }

    fn main() {}
}
