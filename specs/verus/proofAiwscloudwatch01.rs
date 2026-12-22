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
    checked_monthly_cost_spec,
    priced_implies_signal,
    priced_savings_positive,
    rates_all,
    policy_default,
    retention_blocks_guidance,
};

pub open spec fn log_group_spec(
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

pub struct AssessmentLink {
    pub subject_id: u64,
    pub check: CheckId,
    pub evidence: LogGroupEvidence,
    pub evidence_period: u64,
    pub classification: Classification,
}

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

proof fn recovery_preserves_subject_evidence_link(
    subject_id: u64,
    evidence: LogGroupEvidence,
    stale_rate: LogRates,
    recovered_rate: LogRates,
)
    requires
        evidence == log_group_spec(Some(365), Some(200), 100, false, 7),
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

fn verified_storage_cost_arithmetic() {
    let ev = LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: None,
        last_ingestion_days_ago: Some(5),
        storage_gib: 100,
        observed_period: 7,
        retention_locked: false,
    };
    let rates = LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 };
    let result = wcloudwatch01::checked_monthly_cost(ev, rates);
    #[cfg(inventory_verus)]
    proof {
        assert(result == Ok(2_000_000_000_000i128));
    }
}

proof fn infinite_retention_isolated()
    requires
        log_group_spec(None, Some(5), 100, false, 7) == log_group_spec(
            None,
            Some(5),
            100,
            false,
            7,
        ),
    ensures
        classify(
            CheckId::InfiniteLogRetention,
            log_group_spec(None, Some(5), 100, false, 7),
            policy_default(),
            LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 },
        ) == Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven),
        classify(
            CheckId::StaleBilledStorage,
            log_group_spec(None, Some(5), 100, false, 7),
            policy_default(),
            rates_all(),
        ) == Classification::NotEligible,
        classify(
            CheckId::InfiniteLogRetention,
            log_group_spec(None, Some(5), 0, false, 7),
            policy_default(),
            rates_all(),
        ) == Classification::NotEligible,
{
    let ev = log_group_spec(None, Some(5), 100, false, 7);
    let zero_storage = log_group_spec(None, Some(5), 0, false, 7);
    let rates = LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 };
    let policy = CloudWatchPolicy {
        retention_flag_threshold: 100,
        stale_flag_threshold: 100,
        recommended_retention_days: 365,
        stale_after_days: 90,
    };
    assert(classify(CheckId::InfiniteLogRetention, ev, policy, rates)
        == Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven));
    assert(classify(CheckId::InfiniteLogRetention, zero_storage, policy, rates)
        == Classification::NotEligible);
    assert(classify(CheckId::StaleBilledStorage, ev, policy, rates) == Classification::NotEligible);
    assert(assessment_link(11, CheckId::InfiniteLogRetention, ev, policy, rates).subject_id == 11);
    assert(assessment_link(11, CheckId::InfiniteLogRetention, ev, policy, rates).check
        == CheckId::InfiniteLogRetention);
    assert(assessment_link(11, CheckId::InfiniteLogRetention, ev, policy, rates).evidence == ev);
    assert(assessment_link(11, CheckId::InfiniteLogRetention, ev, policy, rates).evidence_period
        == ev.observed_period);
    assert(assessment_link(11, CheckId::InfiniteLogRetention, ev, policy, rates).classification
        == Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven));
    assert(!same_subject_assessment(
        assessment_link(11, CheckId::InfiniteLogRetention, ev, policy, rates),
        assessment_link(11, CheckId::StaleBilledStorage, ev, policy, rates),
    ));
    assert(assessment_link(11, CheckId::StaleBilledStorage, ev, policy, rates).classification
        == Classification::NotEligible);
}

proof fn stale_storage_isolated()
    requires
        log_group_spec(Some(365), Some(200), 100, false, 7) == log_group_spec(
            Some(365),
            Some(200),
            100,
            false,
            7,
        ),
    ensures
        classify(
            CheckId::InfiniteLogRetention,
            log_group_spec(Some(365), Some(200), 100, false, 7),
            policy_default(),
            LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 },
        ) == Classification::NotEligible,
        classify(
            CheckId::StaleBilledStorage,
            log_group_spec(Some(365), Some(200), 100, false, 7),
            policy_default(),
            LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 },
        ) == (Classification::Priced {
            monthly_savings: 2_000_000_000_000int,
            remediation: Some(Remediation::DeleteStaleGroup),
        }),
{
    let ev = log_group_spec(Some(365), Some(200), 100, false, 7);
    let rates = LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 };
    let policy = CloudWatchPolicy {
        retention_flag_threshold: 100,
        stale_flag_threshold: 100,
        recommended_retention_days: 365,
        stale_after_days: 90,
    };
    assert(checked_monthly_cost_spec(ev, rates) == Ok(2_000_000_000_000i128));
    assert(classify(CheckId::InfiniteLogRetention, ev, policy, rates)
        == Classification::NotEligible);
    assert(classify(CheckId::StaleBilledStorage, ev, policy, rates) == (Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::DeleteStaleGroup),
    }));
    assert(priced_implies_signal(CheckId::StaleBilledStorage, ev, policy, rates));
    assert(priced_savings_positive(CheckId::StaleBilledStorage, ev, policy, rates));
    assert(!same_subject_assessment(
        assessment_link(12, CheckId::InfiniteLogRetention, ev, policy, rates),
        assessment_link(12, CheckId::StaleBilledStorage, ev, policy, rates),
    ));
    assert(assessment_link(12, CheckId::InfiniteLogRetention, ev, policy, rates).classification
        == Classification::NotEligible);
    assert(assessment_link(12, CheckId::StaleBilledStorage, ev, policy, rates).subject_id == 12);
    assert(assessment_link(12, CheckId::StaleBilledStorage, ev, policy, rates).check
        == CheckId::StaleBilledStorage);
    assert(assessment_link(12, CheckId::StaleBilledStorage, ev, policy, rates).evidence == ev);
    assert(assessment_link(12, CheckId::StaleBilledStorage, ev, policy, rates).evidence_period
        == ev.observed_period);
    assert(assessment_link(12, CheckId::StaleBilledStorage, ev, policy, rates).classification == (
    Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::DeleteStaleGroup),
    }));
}

proof fn missing_evidence_is_unknown_without_savings() {
    let missing_observation = log_group_spec(Some(365), None, 100, false, 7);
    let no_rate = LogRates { storage_per_gib_month: None, storage_rate_period: 7 };
    assert(classify(CheckId::StaleBilledStorage, missing_observation, policy_default(), rates_all())
        == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    assert(classify(
        CheckId::StaleBilledStorage,
        log_group_spec(Some(365), Some(200), 100, false, 7),
        policy_default(),
        no_rate,
    ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(checked_monthly_cost_spec(missing_observation, no_rate) == Err(
        NotAssessedReason::MissingRate,
    ));
}

proof fn stale_period_and_active_counterexample_fail_closed() {
    let stale_rate = LogRates {
        storage_per_gib_month: Some(20_000_000_000),
        storage_rate_period: 6,
    };
    let observed = log_group_spec(Some(365), Some(200), 100, false, 7);
    assert(classify(CheckId::StaleBilledStorage, observed, policy_default(), stale_rate)
        == Classification::NotAssessed(NotAssessedReason::StaleRatePeriod));

    let active = log_group_spec(Some(365), Some(90), 100, false, 7);
    assert(classify(CheckId::StaleBilledStorage, active, policy_default(), rates_all())
        == Classification::NotEligible);
}

proof fn pricing_accepts_and_rejects_overflow() {
    let rates = LogRates { storage_per_gib_month: Some(20_000_000_000), storage_rate_period: 7 };
    assert(classify(
        CheckId::StaleBilledStorage,
        log_group_spec(Some(365), Some(200), 100, false, 7),
        policy_default(),
        rates,
    ) == (Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::DeleteStaleGroup),
    }));
    assert(classify(
        CheckId::StaleBilledStorage,
        log_group_spec(Some(365), Some(200), 100, false, 7),
        policy_default(),
        rates,
    ) == (Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::DeleteStaleGroup),
    }));
    let overflow_rates = LogRates {
        storage_per_gib_month: Some(20_000_000_000),
        storage_rate_period: 7,
    };
    assert(checked_monthly_cost_spec(
        log_group_spec(Some(365), Some(200), i128::MAX, false, 7),
        overflow_rates,
    ) == Err(NotAssessedReason::ArithmeticOverflow));
    assert(classify(
        CheckId::StaleBilledStorage,
        log_group_spec(Some(365), Some(200), i128::MAX, false, 7),
        policy_default(),
        overflow_rates,
    ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

proof fn stale_classification_uses_configured_policy() {
    let ev = log_group_spec(Some(365), Some(45), 100, false, 7);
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
    assert(classify(CheckId::StaleBilledStorage, ev, shorter, rate) == (Classification::Priced {
        monthly_savings: 2_000_000_000_000int,
        remediation: Some(Remediation::DeleteStaleGroup),
    }));
    assert(classify(CheckId::StaleBilledStorage, ev, longer, rate) == Classification::NotEligible);
    assert(classify(CheckId::StaleBilledStorage, ev, higher_cost_gate, rate)
        == Classification::BelowThreshold { monthly_cost: 2_000_000_000_000int });
}

proof fn threshold_and_duplicate_evidence_are_stable() {
    let at = log_group_spec(Some(365), Some(200), 50, false, 7);
    let below = log_group_spec(Some(365), Some(200), 49, false, 7);
    assert(classify(CheckId::StaleBilledStorage, at, policy_default(), rates_all()) == (
    Classification::Priced {
        monthly_savings: 1_000_000_000_000int,
        remediation: Some(Remediation::DeleteStaleGroup),
    }));
    assert(classify(CheckId::StaleBilledStorage, below, policy_default(), rates_all())
        == Classification::BelowThreshold { monthly_cost: 980_000_000_000int });
    assert(classify(CheckId::StaleBilledStorage, at, policy_default(), rates_all()) == classify(
        CheckId::StaleBilledStorage,
        at,
        policy_default(),
        rates_all(),
    ));
}

proof fn scope_and_protection_are_preserved() {
    assert(classify(CheckId::InfiniteLogRetention, log_stream(), policy_default(), rates_all())
        == Classification::NotEligible);
    let infinite_locked = log_group_spec(None, Some(5), 100, true, 7);
    assert(classify(CheckId::InfiniteLogRetention, infinite_locked, policy_default(), rates_all())
        == Classification::NotAssessed(NotAssessedReason::AvoidableStorageNotProven));
    let locked = log_group_spec(Some(365), Some(200), 100, true, 7);
    assert(classify(CheckId::StaleBilledStorage, locked, policy_default(), rates_all())
        == Classification::Priced { monthly_savings: 2_000_000_000_000int, remediation: None });
    assert(retention_blocks_guidance(
        CheckId::StaleBilledStorage,
        locked,
        policy_default(),
        rates_all(),
    ));
    assert(retention_blocks_guidance(
        CheckId::InfiniteLogRetention,
        infinite_locked,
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
        subject_id > 0 && region_id < u64::MAX && period < u64::MAX && rate >= 0,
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

    assert(0 <= subject_id as int - 1 && subject_id as int - 1 <= u64::MAX as int);
    let wrong_subject_value = (subject_id as int - 1) as u64;
    let wrong_subject = RegionalQuoteLink { quote_subject_id: wrong_subject_value, ..valid };
    assert(!regional_quote_is_authorized(wrong_subject));

    assert(0 <= region_id as int + 1 && region_id as int + 1 <= u64::MAX as int);
    let wrong_region_value = (region_id as int + 1) as u64;
    let wrong_region = RegionalQuoteLink { quote_region_id: wrong_region_value, ..valid };
    assert(!regional_quote_is_authorized(wrong_region));

    assert(0 <= period as int + 1 && period as int + 1 <= u64::MAX as int);
    let stale_period_value = (period as int + 1) as u64;
    let stale_quote = RegionalQuoteLink { quote_period: stale_period_value, ..valid };
    assert(!regional_quote_is_authorized(stale_quote));

    let fabricated_rate = RegionalQuoteLink { rate_per_gib_month: -1i128, ..valid };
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

}
