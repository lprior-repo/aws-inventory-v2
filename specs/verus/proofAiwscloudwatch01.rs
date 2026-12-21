//! Verus witnesses over the production wcloudwatch01 module.
#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wcloudwatch01.rs"]
mod wcloudwatch01;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use wcloudwatch01::{
    CheckId,
    Classification,
    CloudWatchPolicy,
    LogGroupEvidence,
    LogRates,
    NotAssessedReason,
    Remediation,
    ResourceKind,
    CHECK_TABLE_LEN,
    classify,
    priced_implies_signal,
    priced_savings_positive,
    rates_all,
    policy_default,
    retention_blocks_guidance,
};

pub open spec fn log_group(
    retention: Option<i128>,
    days_ago: Option<i128>,
    gib: i128,
    locked: bool,
    period: u64,
) -> LogGroupEvidence {
    LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: retention,
        last_ingestion_days_ago: days_ago,
        storage_gib: gib,
        observed_period: period,
        retention_locked: locked,
    }
}

pub open spec fn log_stream() -> LogGroupEvidence {
    LogGroupEvidence {
        resource_kind: ResourceKind::LogStream,
        retention_in_days: None,
        last_ingestion_days_ago: Some(200),
        storage_gib: 100,
        observed_period: 7,
        retention_locked: false,
    }
}

/// Subject identity belongs to the consumer boundary, not the classifier's
/// evidence record. This proof-side relation links stable identity, check,
/// evidence, observation period, and classification through the production
/// classifier for each pricing state. It is not an implementation proof of
/// the Cargo-only consumer/projection boundary in this Verus module.
pub struct AssessmentLink {
    pub subject_id: u64,
    pub check: CheckId,
    pub evidence: LogGroupEvidence,
    pub evidence_period: u64,
    pub classification: Classification,
}

/// Quote authority is indivisibly tied to the regional subject and evidence
/// period used for pricing and downstream report projection.
pub struct RegionalQuoteLink {
    pub subject_id: u64,
    pub quote_subject_id: u64,
    pub region_id: u64,
    pub evidence_period: u64,
    pub quote_region_id: u64,
    pub quote_period: u64,
    pub quote_is_indexed: bool,
    pub quote_has_cloudwatch_storage_identity: bool,
    pub quote_currency_is_usd: bool,
    pub quote_unit_is_gib_month: bool,
    pub rate_per_gib_month: i128,
}

pub open spec fn regional_quote_is_authorized(link: RegionalQuoteLink) -> bool {
    link.subject_id > 0 && link.subject_id == link.quote_subject_id && link.region_id
        == link.quote_region_id && link.evidence_period == link.quote_period
        && link.quote_is_indexed && link.quote_has_cloudwatch_storage_identity
        && link.quote_currency_is_usd && link.quote_unit_is_gib_month && link.rate_per_gib_month
        >= 0
}

pub open spec fn assessment_link(
    subject_id: u64,
    check: CheckId,
    evidence: LogGroupEvidence,
    policy: CloudWatchPolicy,
    rates: LogRates,
) -> AssessmentLink {
    AssessmentLink {
        subject_id,
        check,
        evidence,
        evidence_period: evidence.observed_period,
        classification: classify(check, evidence, policy, rates),
    }
}

pub open spec fn same_subject_assessment(left: AssessmentLink, right: AssessmentLink) -> bool {
    left.subject_id == right.subject_id && left.check == right.check && left.evidence
        == right.evidence && left.evidence_period == right.evidence_period
}

/// A missing rate period leaves savings unknown; resolving the correct period
/// prices the same subject/check/evidence without changing its identity link.
proof fn recovery_preserves_subject_evidence_link(
    subject_id: u64,
    evidence: LogGroupEvidence,
    stale_rate: LogRates,
    recovered_rate: LogRates,
)
    requires
        evidence == log_group(Some(365), Some(200), 100, false, 7),
        stale_rate == (LogRates {
            storage_per_gib_month: Some(20_000_000_000),
            storage_rate_period: 6,
        }),
        recovered_rate == rates_all(),
    ensures
        assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            stale_rate,
        ).classification == Classification::NotAssessed(NotAssessedReason::StaleRatePeriod),
        assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            stale_rate,
        ).subject_id == subject_id,
        assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            stale_rate,
        ).check == CheckId::StaleBilledStorage,
        assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            stale_rate,
        ).evidence == evidence,
        assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            stale_rate,
        ).evidence_period == evidence.observed_period,
        assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            recovered_rate,
        ).classification == (Classification::Priced {
            monthly_savings: 2_000_000_000_000int,
            remediation: Some(Remediation::DeleteStaleGroup),
        }),
        assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            stale_rate,
        ).subject_id == assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            recovered_rate,
        ).subject_id,
        assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            stale_rate,
        ).evidence == assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            recovered_rate,
        ).evidence,
        assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            stale_rate,
        ).evidence_period == assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            recovered_rate,
        ).evidence_period,
        assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            stale_rate,
        ).classification != assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            recovered_rate,
        ).classification,
        assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            stale_rate,
        ).check == assessment_link(
            subject_id,
            CheckId::StaleBilledStorage,
            evidence,
            policy_default(),
            recovered_rate,
        ).check,
        same_subject_assessment(
            assessment_link(
                subject_id,
                CheckId::StaleBilledStorage,
                evidence,
                policy_default(),
                stale_rate,
            ),
            assessment_link(
                subject_id,
                CheckId::StaleBilledStorage,
                evidence,
                policy_default(),
                recovered_rate,
            ),
        ),
{
    let check = CheckId::StaleBilledStorage;
    let before = assessment_link(subject_id, check, evidence, policy_default(), stale_rate);
    let after = assessment_link(subject_id, check, evidence, policy_default(), recovered_rate);

    assert(before.classification == Classification::NotAssessed(
        NotAssessedReason::StaleRatePeriod,
    ));
    assert(before.subject_id == subject_id);
    assert(before.check == check);
    assert(before.evidence == evidence);
    assert(before.evidence_period == evidence.observed_period);
    assert(after.classification == Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::DeleteStaleGroup),
    });
    assert(before.subject_id == after.subject_id);
    assert(before.check == after.check);
    assert(before.evidence == after.evidence);
    assert(before.evidence_period == after.evidence_period);
    assert(same_subject_assessment(before, after));
}

/// Isolated infinite-retention example:
/// evidence for indefinite retention and the matching monthly component.
proof fn infinite_retention_isolated() {
    let ev = log_group(None, Some(5), 100, false, 7);
    let policy = policy_default();
    let rates = rates_all();
    assert(classify(CheckId::InfiniteLogRetention, ev, policy, rates) == Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::SetRetention),
    });
    assert(classify(CheckId::StaleBilledStorage, ev, policy, rates) == Classification::NotEligible);
    assert(priced_implies_signal(CheckId::InfiniteLogRetention, ev, policy, rates));
    assert(priced_savings_positive(CheckId::InfiniteLogRetention, ev, policy, rates));
    let priced = assessment_link(11, CheckId::InfiniteLogRetention, ev, policy, rates);
    let excluded = assessment_link(11, CheckId::StaleBilledStorage, ev, policy, rates);
    assert(priced.subject_id == 11);
    assert(priced.check == CheckId::InfiniteLogRetention);
    assert(priced.evidence == ev);
    assert(priced.evidence_period == ev.observed_period);
    assert(priced.classification == Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::SetRetention),
    });
    assert(excluded.subject_id == priced.subject_id);
    assert(excluded.evidence == priced.evidence);
    assert(excluded.evidence_period == priced.evidence_period);
    assert(excluded.classification == Classification::NotEligible);
}

/// Isolated stale-storage example: finite retention does not match the
/// infinite-retention ID; stale ingestion and billed GiB price the storage.
proof fn stale_storage_isolated() {
    let ev = log_group(Some(365), Some(200), 100, false, 7);
    let policy = policy_default();
    let rates = rates_all();
    assert(classify(CheckId::InfiniteLogRetention, ev, policy, rates)
        == Classification::NotEligible);
    assert(classify(CheckId::StaleBilledStorage, ev, policy, rates) == Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::DeleteStaleGroup),
    });
    assert(priced_implies_signal(CheckId::StaleBilledStorage, ev, policy, rates));
    assert(priced_savings_positive(CheckId::StaleBilledStorage, ev, policy, rates));
    let excluded = assessment_link(12, CheckId::InfiniteLogRetention, ev, policy, rates);
    let priced = assessment_link(12, CheckId::StaleBilledStorage, ev, policy, rates);
    assert(excluded.subject_id == priced.subject_id);
    assert(excluded.evidence == priced.evidence);
    assert(excluded.evidence_period == priced.evidence_period);
    assert(excluded.classification == Classification::NotEligible);
    assert(priced.subject_id == 12);
    assert(priced.check == CheckId::StaleBilledStorage);
    assert(priced.evidence == ev);
    assert(priced.evidence_period == ev.observed_period);
    assert(priced.classification == Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::DeleteStaleGroup),
    });
}

/// Removing the observation interval or proven rate cannot yield savings.
proof fn missing_evidence_is_unknown_without_savings() {
    let missing_observation = log_group(Some(365), None, 100, false, 7);
    let no_rate = LogRates { storage_per_gib_month: None, storage_rate_period: 7 };
    assert(classify(CheckId::StaleBilledStorage, missing_observation, policy_default(), rates_all())
        == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    assert(classify(
        CheckId::InfiniteLogRetention,
        log_group(None, Some(5), 100, false, 7),
        policy_default(),
        no_rate,
    ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// A rate from a different period cannot bind, and an active counterexample
/// does not match stale storage even when its billed quantity is positive.
proof fn stale_period_and_active_counterexample_fail_closed() {
    let stale_rate = LogRates {
        storage_per_gib_month: Some(20_000_000_000),
        storage_rate_period: 6,
    };
    let observed = log_group(None, Some(5), 100, false, 7);
    assert(classify(CheckId::InfiniteLogRetention, observed, policy_default(), stale_rate)
        == Classification::NotAssessed(NotAssessedReason::StaleRatePeriod));

    let active = log_group(Some(365), Some(90), 100, false, 7);
    assert(classify(CheckId::StaleBilledStorage, active, policy_default(), rates_all())
        == Classification::NotEligible);
}

/// The executable checked-pricing path accepts ordinary quantities and rejects
/// overflow for each stable ID, with classification agreeing on both outcomes.
fn executable_pricing_accepts_and_rejects_overflow() {
    assert(wcloudwatch01::checked_monthly_cost(log_group(None, Some(5), 100, false, 7), rates_all())
        == Ok(2_000_000_000_000));
    assert(classify(
        CheckId::InfiniteLogRetention,
        log_group(None, Some(5), 100, false, 7),
        policy_default(),
        rates_all(),
    ) == Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::SetRetention),
    });
    assert(wcloudwatch01::checked_monthly_cost(
        log_group(Some(365), Some(200), 100, false, 7),
        rates_all(),
    ) == Ok(2_000_000_000_000));
    assert(classify(
        CheckId::StaleBilledStorage,
        log_group(Some(365), Some(200), 100, false, 7),
        policy_default(),
        rates_all(),
    ) == Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::DeleteStaleGroup),
    });
    assert(wcloudwatch01::checked_monthly_cost(
        log_group(None, Some(5), i128::MAX, false, 7),
        LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 },
    ) == Err(NotAssessedReason::ArithmeticOverflow));
    assert(classify(
        CheckId::InfiniteLogRetention,
        log_group(None, Some(5), i128::MAX, false, 7),
        policy_default(),
        LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 },
    ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
    assert(wcloudwatch01::checked_monthly_cost(
        log_group(Some(365), Some(200), i128::MAX, false, 7),
        LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 },
    ) == Err(NotAssessedReason::ArithmeticOverflow));
    assert(classify(
        CheckId::StaleBilledStorage,
        log_group(Some(365), Some(200), i128::MAX, false, 7),
        policy_default(),
        LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 },
    ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

/// The published 90-day value is a default, not a fixed classifier rule:
/// each supplied policy changes the actual stale boundary and cost gate.
proof fn stale_classification_uses_configured_policy() {
    let ev = log_group(Some(365), Some(45), 100, false, 7);
    let rate = rates_all();
    let shorter = CloudWatchPolicy {
        retention_flag_threshold: 100,
        stale_flag_threshold: 100,
        recommended_retention_days: 365,
        stale_after_days: 30,
    };
    let longer = CloudWatchPolicy {
        retention_flag_threshold: 100,
        stale_flag_threshold: 100,
        recommended_retention_days: 365,
        stale_after_days: 60,
    };
    let higher_cost_gate = CloudWatchPolicy {
        retention_flag_threshold: 100,
        stale_flag_threshold: 201,
        recommended_retention_days: 365,
        stale_after_days: 30,
    };
    assert(CHECK_TABLE_LEN == 2);
    assert(classify(CheckId::StaleBilledStorage, ev, shorter, rate) == Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::DeleteStaleGroup),
    });
    assert(classify(CheckId::StaleBilledStorage, ev, longer, rate) == Classification::NotEligible);
    assert(classify(CheckId::StaleBilledStorage, ev, higher_cost_gate, rate)
        == Classification::BelowThreshold { monthly_cost: 2_000_000_000_000int });
}

/// Exact threshold flags while one unit below is below threshold;
/// repeated identical evidence preserves the single decision.
proof fn threshold_and_duplicate_evidence_are_stable() {
    let at = log_group(None, Some(5), 50, false, 7);
    let below = log_group(None, Some(5), 49, false, 7);
    assert(classify(CheckId::InfiniteLogRetention, at, policy_default(), rates_all())
        == Classification::Priced {
        monthly_savings: 1_000_000_000_000int,
        remediation: Some(Remediation::SetRetention),
    });
    assert(classify(CheckId::InfiniteLogRetention, below, policy_default(), rates_all())
        == Classification::BelowThreshold { monthly_cost: 980_000_000_000int });
    assert(classify(CheckId::InfiniteLogRetention, at, policy_default(), rates_all()) == classify(
        CheckId::InfiniteLogRetention,
        at,
        policy_default(),
        rates_all(),
    ));
}

/// Log streams are out of scope. A lock suppresses cleanup guidance but
/// preserves a valid priced assessment.
proof fn scope_and_protection_are_preserved() {
    assert(classify(CheckId::InfiniteLogRetention, log_stream(), policy_default(), rates_all())
        == Classification::NotEligible);
    let locked = log_group(None, Some(5), 100, true, 7);
    assert(classify(CheckId::InfiniteLogRetention, locked, policy_default(), rates_all())
        == Classification::Priced { monthly_savings: 2_000_000_000_000int, remediation: None });
    assert(retention_blocks_guidance(
        CheckId::InfiniteLogRetention,
        locked,
        policy_default(),
        rates_all(),
    ));
}

proof fn regional_quote_authority_is_subject_and_period_bound(
    subject_id: u64,
    region_id: u64,
    period: u64,
    rate: i128,
)
    requires
        subject_id > 0 && rate >= 0,
{
    let valid = RegionalQuoteLink {
        subject_id,
        quote_subject_id: subject_id,
        region_id,
        evidence_period: period,
        quote_region_id: region_id,
        quote_period: period,
        quote_is_indexed: true,
        quote_has_cloudwatch_storage_identity: true,
        quote_currency_is_usd: true,
        quote_unit_is_gib_month: true,
        rate_per_gib_month: rate,
    };
    assert(regional_quote_is_authorized(valid));

    let wrong_subject = RegionalQuoteLink {
        quote_subject_id: if subject_id == u64::MAX {
            subject_id - 1
        } else {
            subject_id + 1
        },
        ..valid
    };
    assert(!regional_quote_is_authorized(wrong_subject));

    let wrong_region = RegionalQuoteLink {
        quote_region_id: if region_id == u64::MAX {
            region_id - 1
        } else {
            region_id + 1
        },
        ..valid
    };
    assert(!regional_quote_is_authorized(wrong_region));

    let stale_quote = RegionalQuoteLink {
        quote_period: if period == u64::MAX {
            period - 1
        } else {
            period + 1
        },
        ..valid
    };
    assert(!regional_quote_is_authorized(stale_quote));

    let fabricated_rate = RegionalQuoteLink { rate_per_gib_month: -1, ..valid };
    assert(!regional_quote_is_authorized(fabricated_rate));

    let fabricated_quote = RegionalQuoteLink { quote_is_indexed: false, ..valid };
    assert(!regional_quote_is_authorized(fabricated_quote));

    let wrong_product = RegionalQuoteLink { quote_has_cloudwatch_storage_identity: false, ..valid };
    assert(!regional_quote_is_authorized(wrong_product));

    let wrong_currency = RegionalQuoteLink { quote_currency_is_usd: false, ..valid };
    assert(!regional_quote_is_authorized(wrong_currency));

    let wrong_unit = RegionalQuoteLink { quote_unit_is_gib_month: false, ..valid };
    assert(!regional_quote_is_authorized(wrong_unit));
}

fn main() {
}

} // verus!
