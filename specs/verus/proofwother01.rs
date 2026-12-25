#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother01.rs"]
mod wother01;

use vstd::prelude::*;
use wother01::*;

verus! {

fn witness_cache_idle() {
    let result = classify_cache_decision(CacheDecision {
        engine_supported: true,
        protected: false,
        retention_locked: false,
        standby: Some(false),
        covered_nodes: 2,
        lookback_days: 30,
        validation: Ok(true),
        remediation: Remediation::OwnerReviewBeforeCacheResizeOrRetirement,
    });
    assert(result == Classification::Idle {
        finding: Finding {
            check: CheckId::IdleElastiCacheCluster,
            evidence: Evidence::CacheCluster { covered_nodes: 2, days: 30 },
            unpriced_reason: UnpricedReason::NoProvenBillableQuantity,
            remediation: Remediation::OwnerReviewBeforeCacheResizeOrRetirement,
        },
    });
}

fn witness_cache_standby_not_eligible() {
    let result = classify_cache_decision(CacheDecision {
        engine_supported: true,
        protected: false,
        retention_locked: false,
        standby: Some(true),
        covered_nodes: 2,
        lookback_days: 30,
        validation: Ok(true),
        remediation: Remediation::OwnerReviewBeforeCacheResizeOrRetirement,
    });
    assert(result == Classification::NotEligible {
        check: CheckId::IdleElastiCacheCluster,
        reason: IneligibleReason::Standby,
    });
}

fn witness_cache_unknown_standby_not_assessed() {
    let result = classify_cache_decision(CacheDecision {
        engine_supported: true,
        protected: false,
        retention_locked: false,
        standby: None,
        covered_nodes: 2,
        lookback_days: 30,
        validation: Ok(true),
        remediation: Remediation::OwnerReviewBeforeCacheResizeOrRetirement,
    });
    assert(result == Classification::NotAssessed {
        check: CheckId::IdleElastiCacheCluster,
        reason: NotAssessedReason::ExclusionEvidenceMissing,
    });
}

fn witness_cache_protected_not_eligible() {
    let result = classify_cache_decision(CacheDecision {
        engine_supported: true,
        protected: true,
        retention_locked: false,
        standby: Some(false),
        covered_nodes: 2,
        lookback_days: 30,
        validation: Ok(true),
        remediation: Remediation::OwnerReviewBeforeCacheResizeOrRetirement,
    });
    assert(result == Classification::NotEligible {
        check: CheckId::IdleElastiCacheCluster,
        reason: IneligibleReason::Protected,
    });
}

fn witness_redshift_idle() {
    let result = classify_redshift_decision(RedshiftDecision {
        protected: false,
        retention_locked: false,
        reserved_or_dr: Some(false),
        lookback_days: 30,
        validation: Ok(true),
        remediation: Remediation::OwnerReviewBeforeRedshiftSuspendOrResize,
    });
    assert(result == Classification::Idle {
        finding: Finding {
            check: CheckId::IdleRedshiftCluster,
            evidence: Evidence::RedshiftCluster { query_days: 30, connection_days: 30 },
            unpriced_reason: UnpricedReason::NoProvenBillableQuantity,
            remediation: Remediation::OwnerReviewBeforeRedshiftSuspendOrResize,
        },
    });
}

fn witness_redshift_reserved_or_dr_not_eligible() {
    let result = classify_redshift_decision(RedshiftDecision {
        protected: false,
        retention_locked: false,
        reserved_or_dr: Some(true),
        lookback_days: 30,
        validation: Ok(true),
        remediation: Remediation::OwnerReviewBeforeRedshiftSuspendOrResize,
    });
    assert(result == Classification::NotEligible {
        check: CheckId::IdleRedshiftCluster,
        reason: IneligibleReason::ReservedOrDisasterRecovery,
    });
}

fn witness_redshift_unknown_reserved_not_assessed() {
    let result = classify_redshift_decision(RedshiftDecision {
        protected: false,
        retention_locked: false,
        reserved_or_dr: None,
        lookback_days: 30,
        validation: Ok(true),
        remediation: Remediation::OwnerReviewBeforeRedshiftSuspendOrResize,
    });
    assert(result == Classification::NotAssessed {
        check: CheckId::IdleRedshiftCluster,
        reason: NotAssessedReason::ExclusionEvidenceMissing,
    });
}

fn witness_redshift_one_query_is_no_finding() {
    let result = classify_redshift_decision(RedshiftDecision {
        protected: false,
        retention_locked: false,
        reserved_or_dr: Some(false),
        lookback_days: 30,
        validation: Ok(false),
        remediation: Remediation::OwnerReviewBeforeRedshiftSuspendOrResize,
    });
    assert(result == Classification::NoFinding {
        check: CheckId::IdleRedshiftCluster,
    });
}

fn witness_redshift_insufficient_evidence_not_assessed() {
    let result = classify_redshift_decision(RedshiftDecision {
        protected: false,
        retention_locked: false,
        reserved_or_dr: Some(false),
        lookback_days: 30,
        validation: Err(NotAssessedReason::PartialWindow),
        remediation: Remediation::OwnerReviewBeforeRedshiftSuspendOrResize,
    });
    assert(result == Classification::NotAssessed {
        check: CheckId::IdleRedshiftCluster,
        reason: NotAssessedReason::PartialWindow,
    });
}

fn main() {}

} // verus!
