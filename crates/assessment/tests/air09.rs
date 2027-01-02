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

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, CurrencyCode, MAX_SAVINGS_AMOUNT_BYTES, MAX_SAVINGS_RECOMMENDATIONS,
    SAVINGS_CSV_HEADER, SavingsAmount, SavingsInputError, SavingsProjectionError,
    SavingsRecommendationInput, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_core::inventory::{AccountId, ResourceId, ResourceKey};
use proptest::prelude::*;

#[path = "../test_support/tests_mqr_support.rs"]
mod tests_mqr_support;
use tests_mqr_support::default_ec2_resource as resource_key;

fn finding(source: &[u8], amount_basis: AmountBasis) -> Result<Finding, Box<dyn Error>> {
    finding_for_account(source, amount_basis, "123456789012")
}

fn finding_for_account(
    source: &[u8],
    amount_basis: AmountBasis,
    account: &str,
) -> Result<Finding, Box<dyn Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(4usize.saturating_add(account.len()))?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(account.as_bytes());
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, &scope)?,
        coverage_class: if amount_basis == AmountBasis::Absent {
            CoverageClass::NoCoverage
        } else {
            CoverageClass::Fresh
        },
        reason_code: if amount_basis == AmountBasis::Absent {
            ReasonCode::FieldAbsent
        } else {
            ReasonCode::None
        },
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis,
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"2",
            subject_key: b"i-0abc1234",
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes([17; 32]),
            period: 17,
            envelope,
        },
    )?)
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    source: &'a [u8],
    status: SectionStatus,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "savings",
        status,
        findings: &[finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(key, source)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn equal_duplicate_view<'a>(
    first_finding: &'a Finding,
    first_key: &'a ResourceKey,
    second_finding: &'a Finding,
    second_key: &'a ResourceKey,
    source: &'a [u8],
    reverse: bool,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let sections = if reverse {
        [
            ("z", first_finding, first_key),
            ("a", second_finding, second_key),
        ]
    } else {
        [
            ("a", first_finding, first_key),
            ("z", second_finding, second_key),
        ]
    };
    let mut builder = ViewBuilder::new();
    for (id, finding, key) in sections {
        let findings = [finding];
        let coverage = [ResourceCoverageEvidence::new(
            key,
            Eligibility::Eligible,
            true,
            source,
        )];
        let source_links = [(key, source)];
        builder.add_section(SectionInput {
            id,
            status: SectionStatus::Complete,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        })?;
    }
    Ok(builder.finish())
}

fn safe_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
    cost_consent: bool,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let inner_policy = if cost_consent {
        policy.with_cost_consent()
    } else {
        policy
    };
    Ok(share_view(view, &inner_policy)?)
}

fn safe_report_redacting_account<'view, 'data>(
    view: &'view AssessmentView<'data>,
    account: AccountId,
    cost_consent: bool,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts = [account];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let inner_policy = if cost_consent {
        policy.with_cost_consent()
    } else {
        policy
    };
    Ok(share_view(view, &inner_policy)?)
}

fn project_amount(amount: &str, cost_consent: bool) -> Result<String, Box<dyn Error>> {
    project_amount_with_basis(
        amount,
        cost_consent,
        AmountBasis::Gross {
            usd_micros: 987_654_321,
        },
    )
}

fn project_amount_with_basis(
    amount: &str,
    cost_consent: bool,
    basis: AmountBasis,
) -> Result<String, Box<dyn Error>> {
    let key = resource_key()?;
    let finding = finding(b"cur://property", basis)?;
    let view = view_for(&finding, &key, b"cur://property", SectionStatus::Partial)?;
    let recommendation = recommendation(&view, Some(amount))?;
    let safe = safe_report(&view, cost_consent)?;
    Ok(encode_savings_csv(&view, &safe, &[recommendation])?)
}

fn recommendation<'a>(
    view: &AssessmentView<'a>,
    amount: Option<&'a str>,
) -> Result<SavingsRecommendationInput<'a>, Box<dyn Error>> {
    recommendation_with_terms(view, amount, "USD", BillingPeriod::Monthly)
}

fn recommendation_with_terms<'a>(
    view: &AssessmentView<'a>,
    amount: Option<&'a str>,
    currency: &'a str,
    period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, Box<dyn Error>> {
    let finding = view.findings().next().ok_or("view has no finding")?;
    Ok(SavingsRecommendationInput::new(
        finding, amount, currency, period,
    )?)
}

#[test]
fn savings_projection_tracks_success_adverse_recovery_without_inventing_amounts()
-> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let success_finding = finding(
        b"cur://success",
        AmountBasis::Gross {
            usd_micros: 12_500_000,
        },
    )?;
    let success_view = view_for(
        &success_finding,
        &key,
        b"cur://success",
        SectionStatus::Complete,
    )?;
    let success_recommendation = recommendation(&success_view, Some("12.50"))?;
    let success_safe = safe_report(&success_view, true)?;
    assert_eq!(
        encode_savings_csv(&success_view, &success_safe, &[success_recommendation])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,12.50,USD,monthly,known\r\n")
    );

    let adverse_finding = finding(
        b"cur://adverse",
        AmountBasis::Gross {
            usd_micros: 987_654_321,
        },
    )?;
    let adverse_view = view_for(
        &adverse_finding,
        &key,
        b"cur://adverse",
        SectionStatus::Partial,
    )?;
    let adverse_recommendation = recommendation(&adverse_view, None)?;
    let adverse_safe = safe_report(&adverse_view, true)?;
    let adverse_csv = encode_savings_csv(&adverse_view, &adverse_safe, &[adverse_recommendation])?;
    assert_eq!(
        adverse_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    assert!(!adverse_csv.contains(",0,"));

    let recovery_finding = finding(
        b"cur://recovery",
        AmountBasis::Gross {
            usd_micros: 80_000_000,
        },
    )?;
    let recovery_view = view_for(
        &recovery_finding,
        &key,
        b"cur://recovery",
        SectionStatus::Complete,
    )?;
    let recovery_recommendation = recommendation(&recovery_view, Some("8.00"))?;
    let recovery_safe = safe_report(&recovery_view, true)?;
    assert_eq!(
        encode_savings_csv(&recovery_view, &recovery_safe, &[recovery_recommendation])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,8.00,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn recommendation_currency_and_period_are_projected() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let finding = finding(
        b"cur://non-default-terms",
        AmountBasis::Gross {
            usd_micros: 125_000_000,
        },
    )?;
    let view = view_for(
        &finding,
        &key,
        b"cur://non-default-terms",
        SectionStatus::Complete,
    )?;
    let recommendation =
        recommendation_with_terms(&view, Some("12.50"), "EUR", BillingPeriod::Quarterly)?;
    let safe = safe_report(&view, true)?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[recommendation])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,12.50,EUR,quarterly,known\r\n"),
    );
    Ok(())
}
#[test]
fn empty_recommendations_keep_the_literal_header() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let finding = finding(b"cur://empty", AmountBasis::Gross { usd_micros: 1 })?;
    let view = view_for(&finding, &key, b"cur://empty", SectionStatus::Complete)?;
    let safe = safe_report(&view, true)?;
    assert_eq!(encode_savings_csv(&view, &safe, &[])?, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn unredacted_export_keeps_json_identity_and_binds_by_report_ordinal() -> Result<(), Box<dyn Error>>
{
    let key = resource_key()?;
    let finding = finding(b"cur://unredacted", AmountBasis::Gross { usd_micros: 1 })?;
    let view = view_for(&finding, &key, b"cur://unredacted", SectionStatus::Complete)?;
    let recommendation = recommendation(&view, Some("1"))?;
    let safe = safe_report(&view, true)?;
    let safe_json: serde_json::Value = serde_json::from_str(safe.json())?;
    let safe_finding = safe.findings().next().ok_or("safe finding missing")?;
    assert!(
        safe_json["sections"][0]["findings"][0]
            .get("stable_id")
            .is_some()
    );
    assert!(
        safe_json["sections"][0]["findings"][0]
            .get("report_local_id")
            .is_none()
    );
    assert_eq!(safe_finding.report_local_id(), None);
    let bound_finding = view.findings().next().ok_or("view finding missing")?;
    assert!(safe.finding_matches(
        0,
        bound_finding.finding(),
        bound_finding.resource(),
        bound_finding.rank()
    ));
    assert_eq!(
        encode_savings_csv(&view, &safe, &[recommendation])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,1,USD,monthly,known\r\n"),
    );
    Ok(())
}

fn section<'a, 'input>(
    id: &'a str,
    findings: &'input [&'a Finding],
    coverage: &'input [ResourceCoverageEvidence<'a>],
    source_links: &'input [(&'a ResourceKey, &'a [u8])],
    observed_at_ms: u64,
) -> SectionInput<'a, 'input> {
    SectionInput {
        id,
        status: SectionStatus::Complete,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links,
        scope_explanations: &[],
        observed_at_ms,
    }
}

#[test]
fn many_recommendations_keep_their_own_order_and_amounts() -> Result<(), Box<dyn Error>> {
    const COUNT: usize = 64;
    let key = resource_key()?;
    let labels: Vec<String> = (0..COUNT)
        .map(|index| format!("cur://many-{index:03}"))
        .collect();
    let amounts: Vec<String> = (0..COUNT).map(|index| format!("{index}.25")).collect();
    let findings = labels
        .iter()
        .map(|label| finding(label.as_bytes(), AmountBasis::Gross { usd_micros: 1 }))
        .collect::<Result<Vec<_>, _>>()?;
    let mut builder = ViewBuilder::new();
    for (label, finding) in labels.iter().zip(&findings) {
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            label.as_bytes(),
        )];
        builder.add_section(section(
            label,
            &[finding],
            &coverage,
            &[(&key, label.as_bytes())],
            1_735_689_600_000,
        ))?;
    }
    let view = builder.finish();
    let safe = safe_report(&view, true)?;
    let mut recommendations = view
        .findings()
        .zip(&amounts)
        .map(|(finding, amount)| {
            SavingsRecommendationInput::new(finding, Some(amount), "USD", BillingPeriod::Monthly)
        })
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(recommendations.len(), COUNT);
    recommendations.reverse();
    let expected = amounts
        .iter()
        .rev()
        .fold(String::from(SAVINGS_CSV_HEADER), |csv, amount| {
            csv + &format!("123456789012,{amount},USD,monthly,known\r\n")
        });
    assert_eq!(
        encode_savings_csv(&view, &safe, &recommendations)?,
        expected
    );

    let repeated = *recommendations.first().ok_or("no recommendation")?;
    recommendations.push(repeated);
    assert_eq!(
        encode_savings_csv(&view, &safe, &recommendations),
        Err(SavingsProjectionError::UnboundEvidence),
    );
    Ok(())
}

#[test]
fn a_historical_match_withholds_the_amount_beside_a_current_one() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let (old_source, new_source) = (&b"cur://replaced"[..], &b"cur://current"[..]);
    let old = finding(old_source, AmountBasis::Gross { usd_micros: 1 })?;
    let new = finding(new_source, AmountBasis::Gross { usd_micros: 1 })?;
    let coverage = |source| {
        [ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            source,
        )]
    };
    let mut builder = ViewBuilder::new();
    builder.add_section(section(
        "savings",
        &[&old],
        &coverage(old_source),
        &[(&key, old_source)],
        1_735_689_600_000,
    ))?;
    let before = view_for(&old, &key, old_source, SectionStatus::Complete)?;
    let old_finding = before.findings().next().ok_or("no finding")?;
    builder.replace_section(section(
        "savings",
        &[&new],
        &coverage(new_source),
        &[(&key, new_source)],
        1_735_689_600_001,
    ))?;
    let view = builder.finish();
    let safe = safe_report(&view, true)?;
    let historical =
        SavingsRecommendationInput::new(old_finding, Some("5"), "USD", BillingPeriod::Monthly)?;
    let current = recommendation(&view, Some("7"))?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[historical, current])?,
        format!(
            "{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n\
             123456789012,7,USD,monthly,known\r\n"
        ),
    );
    Ok(())
}

#[test]
fn duplicate_finding_occurrence_fails_closed() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let duplicated_finding = finding(
        b"cur://duplicate-occurrence",
        AmountBasis::Gross { usd_micros: 100 },
    )?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        b"cur://duplicate-occurrence",
    )];
    let source_links = [(&key, &b"cur://duplicate-occurrence"[..])];
    let duplicate_section = SectionInput {
        id: "duplicate",
        status: SectionStatus::Complete,
        findings: &[&duplicated_finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_001,
    };
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "savings",
        status: SectionStatus::Complete,
        findings: &[&duplicated_finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    builder.add_section(duplicate_section)?;
    let duplicate_view = builder.finish();
    let recommendation = recommendation(&duplicate_view, Some("1.00"))?;
    let safe = safe_report(&duplicate_view, true)?;
    assert_eq!(
        encode_savings_csv(&duplicate_view, &safe, &[recommendation]),
        Err(SavingsProjectionError::UnboundEvidence),
    );
    Ok(())
}

#[test]
fn equal_distinct_allocation_duplicates_fail_in_either_order() -> Result<(), Box<dyn Error>> {
    let first_finding = Box::new(finding(
        b"cur://equal-distinct-allocation",
        AmountBasis::Gross { usd_micros: 100 },
    )?);
    let second_finding = Box::new(finding(
        b"cur://equal-distinct-allocation",
        AmountBasis::Gross { usd_micros: 100 },
    )?);
    let first_key = Box::new(resource_key()?);
    let second_key = Box::new(resource_key()?);
    assert_eq!(first_finding.as_ref(), second_finding.as_ref());
    assert_eq!(first_key.as_ref(), second_key.as_ref());
    assert!(!std::ptr::eq(
        first_finding.as_ref(),
        second_finding.as_ref()
    ));
    assert!(!std::ptr::eq(first_key.as_ref(), second_key.as_ref()));

    for reverse in [false, true] {
        let view = equal_duplicate_view(
            first_finding.as_ref(),
            first_key.as_ref(),
            second_finding.as_ref(),
            second_key.as_ref(),
            b"cur://equal-distinct-allocation",
            reverse,
        )?;
        let mut bindings = view.findings();
        let first = bindings.next().ok_or("first duplicate missing")?;
        let second = bindings.next().ok_or("second duplicate missing")?;
        assert!(bindings.next().is_none());
        assert_eq!(first.finding(), second.finding());
        assert_eq!(first.resource(), second.resource());
        assert_eq!(first.rank(), second.rank());
        assert!(!std::ptr::eq(first.finding(), second.finding()));
        assert!(!std::ptr::eq(first.resource(), second.resource()));

        let recommendation =
            SavingsRecommendationInput::new(first, Some("1.00"), "USD", BillingPeriod::Monthly)?;
        let safe = safe_report(&view, true)?;
        assert_eq!(
            encode_savings_csv(&view, &safe, &[recommendation]),
            Err(SavingsProjectionError::UnboundEvidence),
        );
    }
    Ok(())
}

#[test]
fn an_unmatched_full_finding_identity_is_rejected() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let view_finding = finding(b"cur://view", AmountBasis::Gross { usd_micros: 10 })?;
    let view = view_for(&view_finding, &key, b"cur://view", SectionStatus::Complete)?;
    let foreign_finding = finding(b"cur://foreign", AmountBasis::Gross { usd_micros: 10 })?;
    let foreign_view = view_for(
        &foreign_finding,
        &key,
        b"cur://foreign",
        SectionStatus::Complete,
    )?;
    let recommendation = recommendation(&foreign_view, Some("1"))?;
    let safe = safe_report(&view, true)?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[recommendation]),
        Err(SavingsProjectionError::UnboundEvidence)
    );
    Ok(())
}

#[test]
fn input_limits_and_empty_unknown_are_explicit() -> Result<(), Box<dyn Error>> {
    let at_limit = "7".repeat(MAX_SAVINGS_AMOUNT_BYTES);
    assert_eq!(SavingsAmount::new(&at_limit)?.as_str(), at_limit);
    let too_long = format!("{at_limit}7");
    assert_eq!(
        SavingsAmount::new(&too_long),
        Err(SavingsInputError::InvalidAmount)
    );
    assert_eq!(
        SavingsAmount::new(""),
        Err(SavingsInputError::InvalidAmount)
    );
    assert_eq!(
        SavingsAmount::new(".5"),
        Err(SavingsInputError::InvalidAmount)
    );
    assert_eq!(
        SavingsAmount::new("1."),
        Err(SavingsInputError::InvalidAmount)
    );
    assert_eq!(
        SavingsAmount::new("1.2.3"),
        Err(SavingsInputError::InvalidAmount)
    );
    assert_eq!(CurrencyCode::new("USD")?.as_str(), "USD");
    assert_eq!(
        CurrencyCode::new("usd"),
        Err(SavingsInputError::InvalidCurrency)
    );
    assert_eq!(
        CurrencyCode::new("US"),
        Err(SavingsInputError::InvalidCurrency)
    );
    for formula_like in ["=1", "+1", "-1", "@SUM(1)", "\t1"] {
        assert_eq!(
            SavingsAmount::new(formula_like),
            Err(SavingsInputError::InvalidAmount)
        );
    }
    Ok(())
}

#[test]
fn redacted_account_is_blank_and_uses_safe_report_binding() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let finding = finding(
        b"cur://redacted-account",
        AmountBasis::Gross { usd_micros: 100 },
    )?;
    let view = view_for(
        &finding,
        &key,
        b"cur://redacted-account",
        SectionStatus::Complete,
    )?;
    let recommendation = recommendation(&view, Some("1.00"))?;
    let safe = safe_report_redacting_account(&view, key.account.clone(), true)?;
    let safe_json: serde_json::Value = serde_json::from_str(safe.json())?;
    assert_eq!(
        safe_json["sections"][0]["findings"][0]["report_local_id"],
        0
    );
    assert!(
        safe_json["sections"][0]["findings"][0]
            .get("stable_id")
            .is_none()
    );
    let safe_finding = safe.findings().next().ok_or("safe finding missing")?;
    assert_eq!(safe_finding.report_local_id(), Some(0));
    assert_eq!(
        encode_savings_csv(&view, &safe, &[recommendation])?,
        format!("{SAVINGS_CSV_HEADER},1.00,USD,monthly,known\r\n"),
    );
    Ok(())
}

#[test]
fn identical_finding_under_another_account_does_not_bind() -> Result<(), Box<dyn Error>> {
    let first = resource_key()?;
    let second = ResourceKey {
        account: AccountId::parse("999999999999")?,
        ..first.clone()
    };
    let first_finding = finding_for_account(
        b"cur://same-finding",
        AmountBasis::Gross { usd_micros: 100 },
        first.account.as_str(),
    )?;
    let second_finding = finding_for_account(
        b"cur://same-finding",
        AmountBasis::Gross { usd_micros: 100 },
        second.account.as_str(),
    )?;
    let first_view = view_for(
        &first_finding,
        &first,
        b"cur://same-finding",
        SectionStatus::Complete,
    )?;
    let second_view = view_for(
        &second_finding,
        &second,
        b"cur://same-finding",
        SectionStatus::Complete,
    )?;
    let recommendation = recommendation(&first_view, Some("1.00"))?;
    let safe = safe_report(&second_view, true)?;
    assert_eq!(
        encode_savings_csv(&first_view, &safe, &[recommendation]),
        Err(SavingsProjectionError::UnboundEvidence),
    );
    Ok(())
}

#[test]
fn recommendation_count_is_bounded_before_projection() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let finding = finding(b"cur://bounded", AmountBasis::Gross { usd_micros: 1 })?;
    let view = view_for(&finding, &key, b"cur://bounded", SectionStatus::Complete)?;
    let recommendation = recommendation(&view, Some("1"))?;
    let excessive = vec![recommendation; MAX_SAVINGS_RECOMMENDATIONS + 1];
    let safe = safe_report(&view, true)?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &excessive),
        Err(SavingsProjectionError::TooManyRecommendations {
            actual: MAX_SAVINGS_RECOMMENDATIONS + 1,
            max: MAX_SAVINGS_RECOMMENDATIONS,
        })
    );
    Ok(())
}

#[test]
fn cost_consent_gates_only_the_supplied_recommendation() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let absent_cost = finding(b"cur://absent-cost", AmountBasis::Absent)?;
    let absent_view = view_for(
        &absent_cost,
        &key,
        b"cur://absent-cost",
        SectionStatus::Partial,
    )?;
    let supplied_absent_cost = recommendation(&absent_view, Some("3.75"))?;
    let consented_absent_cost = safe_report(&absent_view, true)?;
    assert_eq!(
        encode_savings_csv(
            &absent_view,
            &consented_absent_cost,
            &[supplied_absent_cost]
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,3.75,USD,monthly,known\r\n"),
    );

    let known_cost = finding(
        b"cur://known-cost",
        AmountBasis::Gross {
            usd_micros: 987_654_321,
        },
    )?;
    let known_view = view_for(
        &known_cost,
        &key,
        b"cur://known-cost",
        SectionStatus::Partial,
    )?;
    let supplied = recommendation(&known_view, Some("3.75"))?;
    let consented = safe_report(&known_view, true)?;
    assert_eq!(
        encode_savings_csv(&known_view, &consented, &[supplied])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,3.75,USD,monthly,known\r\n"),
    );

    let withheld = safe_report(&known_view, false)?;
    assert_eq!(
        encode_savings_csv(&known_view, &withheld, &[supplied])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    let missing = recommendation(&known_view, None)?;
    assert_eq!(
        encode_savings_csv(&known_view, &consented, &[missing])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    Ok(())
}

proptest! {
    #[test]
    fn bounded_digit_decimals_are_accepted(
        whole in "[0-9]{1,55}",
        fraction in prop::option::of("[0-9]{1,8}"),
    ) {
        let value = match fraction {
            Some(present_fraction) => format!("{whole}.{present_fraction}"),
            None => whole,
        };
        prop_assert!(value.len() <= MAX_SAVINGS_AMOUNT_BYTES);
        prop_assert_eq!(
            SavingsAmount::new(&value).map(SavingsAmount::as_str),
            Ok(value.as_str()),
        );
    }

    #[test]
    fn three_uppercase_ascii_letters_form_a_currency(code in "[A-Z]{3}") {
        prop_assert_eq!(CurrencyCode::new(&code).map(CurrencyCode::as_str), Ok(code.as_str()));
    }

    #[test]
    fn arbitrary_free_form_amounts_and_currencies_obey_validated_grammar(
        amount in any::<String>(),
        currency in any::<String>(),
    ) {
        if let Ok(valid_amount) = SavingsAmount::new(&amount) {
            let bytes = valid_amount.as_str().as_bytes();
            let periods = bytes.iter().filter(|byte| **byte == b'.').count();
            prop_assert!(!bytes.is_empty());
            prop_assert!(bytes.len() <= MAX_SAVINGS_AMOUNT_BYTES);
            prop_assert!(periods <= 1);
            prop_assert!(bytes.iter().all(|byte| byte.is_ascii_digit() || *byte == b'.'));
            if let Some(index) = bytes.iter().position(|byte| *byte == b'.') {
                prop_assert!(index > 0);
                prop_assert!(index.checked_add(1).is_some_and(|start| start < bytes.len()));
            }
        }
        if let Ok(valid_currency) = CurrencyCode::new(&currency) {
            prop_assert_eq!(valid_currency.as_str().len(), 3);
            prop_assert!(valid_currency.as_str().bytes().all(|byte| byte.is_ascii_uppercase()));
        }
    }

    #[test]
    fn arbitrary_redacted_resource_keys_keep_the_account_column_blank(
        account in "[0-9]{12}",
    ) {
        let result = (|| -> Result<String, Box<dyn Error>> {
            let key = ResourceKey {
                account: AccountId::parse(&account)?,
                ..resource_key()?
            };
            let finding = finding_for_account(
                b"cur://arbitrary-redacted-account",
                AmountBasis::Gross { usd_micros: 1 },
                key.account.as_str(),
            )?;
            let view = view_for(
                &finding,
                &key,
                b"cur://arbitrary-redacted-account",
                SectionStatus::Complete,
            )?;
            let recommendation = recommendation(&view, Some("1"))?;
            let safe = safe_report_redacting_account(&view, key.account.clone(), true)?;
            Ok(encode_savings_csv(&view, &safe, &[recommendation])?)
        })();
        match result {
            Ok(csv) => prop_assert_eq!(csv, format!("{SAVINGS_CSV_HEADER},1,USD,monthly,known\r\n")),
            Err(error) => prop_assert!(error.to_string().starts_with("invalid share redaction policy:")),
        }
    }

    #[test]
    fn arbitrary_valid_amount_uses_consent_and_never_finding_cost(amount in "[0-9]{1,64}") {
        let result = (|| -> Result<(String, String, String), Box<dyn Error>> {
            Ok((
                project_amount(&amount, true)?,
                project_amount(&amount, false)?,
                project_amount_with_basis(&amount, false, AmountBasis::Gross { usd_micros: 0 })?,
            ))
        })();
        let Ok((visible, withheld, withheld_zero_finding)) = result else {
            return Err(proptest::test_runner::TestCaseError::fail("valid amount projection failed"));
        };
        prop_assert_eq!(visible, format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n"));
        prop_assert_eq!(withheld.as_str(), format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"));
        prop_assert_eq!(withheld_zero_finding, withheld);
    }
}

#[test]
fn known_zero_savings_requires_explicit_evidence_and_consent() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let source = b"cur://known-zero";
    let zero = finding(source, AmountBasis::KnownZero)?;
    let view = view_for(&zero, &key, source, SectionStatus::Complete)?;
    let finding_view = view.findings().next().ok_or("known-zero finding missing")?;
    let explicit =
        SavingsRecommendationInput::known_zero(finding_view, "USD", BillingPeriod::Monthly)?;
    let ordinary = recommendation(&view, None)?;
    let consented = safe_report(&view, true)?;
    let withheld = safe_report(&view, false)?;
    assert_eq!(
        encode_savings_csv(&view, &consented, &[explicit])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,known\r\n"),
    );
    assert_eq!(
        encode_savings_csv(&view, &withheld, &[explicit])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    assert_eq!(
        encode_savings_csv(&view, &consented, &[ordinary])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );

    for basis in [AmountBasis::Gross { usd_micros: 0 }, AmountBasis::Absent] {
        let not_known_zero = finding(source, basis)?;
        let resolved_view = view_for(&not_known_zero, &key, source, SectionStatus::Partial)?;
        let fv = resolved_view
            .findings()
            .next()
            .ok_or("non-known-zero finding missing")?;
        assert_eq!(
            SavingsRecommendationInput::known_zero(fv, "USD", BillingPeriod::Monthly),
            Err(SavingsInputError::InvalidKnownZeroEvidence),
        );
    }
    Ok(())
}

#[test]
fn historical_known_zero_savings_remains_unknown_with_consent() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let (old_source, new_source) = (
        &b"cur://known-zero-old"[..],
        &b"cur://known-zero-current"[..],
    );
    let old = finding(old_source, AmountBasis::KnownZero)?;
    let new = finding(new_source, AmountBasis::Gross { usd_micros: 1 })?;
    let coverage = |source| {
        [ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            source,
        )]
    };
    let mut builder = ViewBuilder::new();
    builder.add_section(section(
        "savings",
        &[&old],
        &coverage(old_source),
        &[(&key, old_source)],
        1_735_689_600_000,
    ))?;
    let before = view_for(&old, &key, old_source, SectionStatus::Complete)?;
    let historical = SavingsRecommendationInput::known_zero(
        before
            .findings()
            .next()
            .ok_or("historical finding missing")?,
        "USD",
        BillingPeriod::Monthly,
    )?;
    builder.replace_section(section(
        "savings",
        &[&new],
        &coverage(new_source),
        &[(&key, new_source)],
        1_735_689_600_001,
    ))?;
    let view = builder.finish();
    let safe = safe_report(&view, true)?;
    let current = recommendation(&view, Some("7"))?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[historical, current])?,
        format!(
            "{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n\
             123456789012,7,USD,monthly,known\r\n"
        ),
    );
    Ok(())
}
