#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wlambda05.rs"]
mod wlambda05;

use vstd::prelude::*;
use wlambda05::{
    CheckId, Classification, FunctionEvidence, LambdaPolicy, LambdaRates, NotAssessedReason,
    alias_name_is_test_spec,
};

verus! {

proof fn exactly_ten_percent_price_delta_is_priced()
    ensures
        wlambda05::classify_arch_spec(
            FunctionEvidence {
                architecture: wlambda05::Architecture::X86_64,
                architecture_compatible: Some(true),
                duration_gb_seconds: Some(1i128),
                requests: Some(1i128),
                arch_share_scaled: Some(10_000),
                alias_name: None,
                alias_invocations_90d: None,
                alias_references_complete: None,
                alias_has_production_reference: None,
                alias_has_event_source_mapping: None,
            },
            LambdaPolicy,
            LambdaRates {
                x86_rate_per_gb_second: Some(100_000),
                arm_rate_per_gb_second: Some(90_000),
            },
        ) == (Classification::Priced { monthly_savings: 1 }),
{
    assert(wlambda05::classify_arch_spec(
        FunctionEvidence {
            architecture: wlambda05::Architecture::X86_64,
            architecture_compatible: Some(true),
            duration_gb_seconds: Some(1i128),
            requests: Some(1i128),
            arch_share_scaled: Some(10_000),
            alias_name: None,
            alias_invocations_90d: None,
            alias_references_complete: None,
            alias_has_production_reference: None,
            alias_has_event_source_mapping: None,
        },
        LambdaPolicy,
        LambdaRates {
            x86_rate_per_gb_second: Some(100_000),
            arm_rate_per_gb_second: Some(90_000),
        },
    ) == (Classification::Priced { monthly_savings: 1 })) by (compute);
}

proof fn positive_price_delta_is_priced()
    ensures
        wlambda05::classify_spec(
            CheckId::ArchPriceDelta,
            FunctionEvidence {
                architecture: wlambda05::Architecture::X86_64,
                architecture_compatible: Some(true),
                duration_gb_seconds: Some(1i128),
                requests: Some(1i128),
                arch_share_scaled: Some(10_000),
                alias_name: None,
                alias_invocations_90d: None,
                alias_references_complete: None,
                alias_has_production_reference: None,
                alias_has_event_source_mapping: None,
            },
            LambdaPolicy,
            LambdaRates {
                x86_rate_per_gb_second: Some(100_000),
                arm_rate_per_gb_second: Some(90_000),
            },
        ) == (Classification::Priced { monthly_savings: 1 }),
{
    assert(wlambda05::classify_arch_spec(
        FunctionEvidence {
            architecture: wlambda05::Architecture::X86_64,
            architecture_compatible: Some(true),
            duration_gb_seconds: Some(1i128),
            requests: Some(1i128),
            arch_share_scaled: Some(10_000),
            alias_name: None,
            alias_invocations_90d: None,
            alias_references_complete: None,
            alias_has_production_reference: None,
            alias_has_event_source_mapping: None,
        },
        LambdaPolicy,
        LambdaRates {
            x86_rate_per_gb_second: Some(100_000),
            arm_rate_per_gb_second: Some(90_000),
        },
    ) == (Classification::Priced { monthly_savings: 1 })) by (compute);
}

proof fn positive_delta_below_ten_percent_is_rejected()
    ensures
        wlambda05::classify_arch_spec(
            FunctionEvidence {
                architecture: wlambda05::Architecture::X86_64,
                architecture_compatible: Some(true),
                duration_gb_seconds: Some(1i128),
                requests: Some(1i128),
                arch_share_scaled: Some(10_000),
                alias_name: None,
                alias_invocations_90d: None,
                alias_references_complete: None,
                alias_has_production_reference: None,
                alias_has_event_source_mapping: None,
            },
            LambdaPolicy,
            LambdaRates {
                x86_rate_per_gb_second: Some(1_000_000),
                arm_rate_per_gb_second: Some(910_000),
            },
        ) == Classification::NotEligible,
{
    assert(wlambda05::classify_arch_spec(
        FunctionEvidence {
            architecture: wlambda05::Architecture::X86_64,
            architecture_compatible: Some(true),
            duration_gb_seconds: Some(1i128),
            requests: Some(1i128),
            arch_share_scaled: Some(10_000),
            alias_name: None,
            alias_invocations_90d: None,
            alias_references_complete: None,
            alias_has_production_reference: None,
            alias_has_event_source_mapping: None,
        },
        LambdaPolicy,
        LambdaRates {
            x86_rate_per_gb_second: Some(1_000_000),
            arm_rate_per_gb_second: Some(910_000),
        },
    ) == Classification::NotEligible);
}

proof fn alias_requires_complete_nonproduction_zero_invocation_evidence(evidence: FunctionEvidence)
    requires
        match evidence.alias_name { Some(name) => wlambda05::alias_name_is_test_spec(name), None => false },
        evidence.alias_invocations_90d == Some(0i128),
        evidence.alias_references_complete == Some(true),
        evidence.alias_has_production_reference == Some(false),
        evidence.alias_has_event_source_mapping == Some(false),
    ensures
        wlambda05::classify_alias_spec(evidence, LambdaPolicy)
            == (Classification::BelowThreshold { monthly_cost: 0 }),
{
    assert(wlambda05::classify_alias_spec(evidence, LambdaPolicy    ) == (Classification::BelowThreshold { monthly_cost: 0 }));
}

proof fn incomplete_alias_evidence_is_not_assessed()
    ensures
        wlambda05::classify_alias_spec(
            FunctionEvidence {
                architecture: wlambda05::Architecture::Arm64,
                architecture_compatible: None,
                duration_gb_seconds: None,
                requests: None,
                arch_share_scaled: None,
                alias_name: None,
                alias_invocations_90d: None,
                alias_references_complete: None,
                alias_has_production_reference: None,
                alias_has_event_source_mapping: None,
            },
            LambdaPolicy,
        ) == Classification::NotAssessed(NotAssessedReason::MissingAliasEvidence),
{
    assert(wlambda05::classify_alias_spec(
        FunctionEvidence {
            architecture: wlambda05::Architecture::Arm64,
            architecture_compatible: None,
            duration_gb_seconds: None,
            requests: None,
            arch_share_scaled: None,
            alias_name: None,
            alias_invocations_90d: None,
            alias_references_complete: None,
            alias_has_production_reference: None,
            alias_has_event_source_mapping: None,
        },
        LambdaPolicy,
    ) == Classification::NotAssessed(NotAssessedReason::MissingAliasEvidence));
}

proof fn active_invocation_excludes_test_alias(evidence: FunctionEvidence)
    requires
        match evidence.alias_name { Some(name) => wlambda05::alias_name_is_test_spec(name), None => false },
        evidence.alias_invocations_90d == Some(1i128),
        evidence.alias_references_complete == Some(true),
        evidence.alias_has_production_reference == Some(false),
        evidence.alias_has_event_source_mapping == Some(false),
    ensures
        wlambda05::classify_alias_spec(evidence, LambdaPolicy) == Classification::NotEligible,
{
    assert(wlambda05::classify_alias_spec(evidence, LambdaPolicy) == Classification::NotEligible);
}

proof fn production_reference_excludes_test_alias(evidence: FunctionEvidence)
    requires
        match evidence.alias_name { Some(name) => wlambda05::alias_name_is_test_spec(name), None => false },
        evidence.alias_invocations_90d == Some(0i128),
        evidence.alias_references_complete == Some(true),
        evidence.alias_has_production_reference == Some(true),
        evidence.alias_has_event_source_mapping == Some(false),
    ensures
        wlambda05::classify_alias_spec(evidence, LambdaPolicy) == Classification::NotEligible,
{
    assert(wlambda05::classify_alias_spec(evidence, LambdaPolicy) == Classification::NotEligible);
}

} // verus!
