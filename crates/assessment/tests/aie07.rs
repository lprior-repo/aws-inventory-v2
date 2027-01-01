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

use inventory_assessment::{
    evidence::{e04, e05, e06, e07, fact::NextAction},
    prices::p01::{Currency, Money},
};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId, Tag, TagCoverage, TagObservation,
};
use std::error::Error;

fn ensure(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn scope() -> Result<ScopeKey, Box<dyn Error>> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstances")?,
        None,
    )?)
}

fn opportunities(
    rows: &[(&ResourceKey, bool, Option<Money>, Option<Money>)],
    scope_outcome: ScopeOutcome,
) -> Result<e05::Assessment, Box<dyn Error>> {
    let outcomes = vec![scope_outcome; rows.len()];
    opportunities_with_scope_outcomes(rows, &outcomes)
}

fn opportunities_with_scope_outcomes(
    rows: &[(&ResourceKey, bool, Option<Money>, Option<Money>)],
    scope_outcomes: &[ScopeOutcome],
) -> Result<e05::Assessment, Box<dyn Error>> {
    if rows.len() != scope_outcomes.len() {
        return Err("scope outcomes must match recommendation rows".into());
    }
    let recommendations: Vec<e05::Recommendation<'_>> = rows
        .iter()
        .map(
            |(resource, eligible, verified, uncertain)| e05::Recommendation {
                resource,
                component: "compute",
                interval_start_ms: 10,
                interval_end_ms: 20,
                alternative_group: "candidate",
                estimate: match uncertain {
                    Some(present_uncertain) => e05::Estimate::Breakdown {
                        gross: Money::new(7, Currency::USD),
                        incremental: verified.unwrap_or(Money::new(0, Currency::USD)),
                        uncertain: *present_uncertain,
                    },
                    None => {
                        e05::Estimate::Incremental(verified.unwrap_or(Money::new(0, Currency::USD)))
                    }
                },
                verified: *verified,
                eligible: *eligible,
                source_evidence: if *eligible {
                    "cost-report/verified"
                } else {
                    "cost-report/default"
                },
            },
        )
        .collect();
    let scopes: Vec<e05::ResourceScope<'_>> = rows
        .iter()
        .zip(scope_outcomes)
        .map(|((resource, ..), outcome)| e05::ResourceScope {
            resource,
            outcome: *outcome,
            source_evidence: "inventory/DescribeInstances",
        })
        .collect();
    Ok(e05::deduplicate(&recommendations, &scopes)?)
}

fn boundary(
    rows: &[(&ResourceKey, e04::ResourceEligibility)],
    scope_outcome: ScopeOutcome,
    evidence: &e05::Assessment,
    rule_id: &str,
    check: e06::RuleCheck,
    top: usize,
) -> Result<e07::Assessment, Box<dyn Error>> {
    let source = scope()?;
    let resources: Vec<e04::ResourceInput<'_>> = rows
        .iter()
        .map(|(key, eligibility)| e04::ResourceInput {
            key,
            eligibility: *eligibility,
            age: e04::AgeEvidence {
                created_at_ms: Some(0),
                evaluated_at_ms: 100,
            },
            source_scope: &source,
            tags: e04::TagEvidence::NotApplicable,
            absence: None,
            maximum_field_age_ms: 100,
        })
        .collect();
    let scopes = [e04::ScopeEvidence {
        scope: &source,
        outcome: scope_outcome,
    }];
    let intake = e04::compile_intake(e04::AgePolicy::new(0)?, &resources, &[], &[], &scopes)?;
    let definitions = [e06::RuleDefinition::new("covered", "1", check)?];
    let registry = e06::RuleRegistry::new(&definitions)?;
    let evaluation = e06::evaluate(&registry, &intake)?;
    Ok(e07::assess(&intake, &evaluation, rule_id, evidence, top)?)
}

#[test]
fn incomplete_default_scope_does_not_block_eligible_assessment() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let d = key("i-00000000000000002")?;
    let evidence = opportunities_with_scope_outcomes(
        &[
            (&a, true, Some(Money::new(5, Currency::USD)), None),
            (&d, false, None, None),
        ],
        &[ScopeOutcome::Complete, ScopeOutcome::Partial],
    )?;
    let intake_rows = [
        (&a, e04::ResourceEligibility::Eligible),
        (&d, e04::ResourceEligibility::Default),
    ];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        5,
    )?;
    let e07::Assessment::Assessed {
        eligible_resources,
        default_resources,
        opportunities,
    } = result
    else {
        return Err("partial default evidence blocked covered eligible results".into());
    };
    ensure(eligible_resources == 1, "eligible resource count")?;
    ensure(default_resources == 1, "default resource count")?;
    let [opportunity] = opportunities.as_ref() else {
        return Err("expected one opportunity".into());
    };
    ensure(opportunity.resource == a, "eligible resource opportunity")?;
    Ok(())
}

#[test]
fn assessed_view_excludes_default_rows_and_orders_ties_deterministically()
-> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let b = key("i-00000000000000002")?;
    let d = key("i-00000000000000003")?;
    let rows: Vec<(&ResourceKey, bool, Option<Money>, Option<Money>)> = vec![
        (
            &a,
            true,
            Some(Money::new(5, Currency::USD)),
            Some(Money::new(2, Currency::USD)),
        ),
        (
            &b,
            true,
            Some(Money::new(5, Currency::USD)),
            Some(Money::new(2, Currency::USD)),
        ),
        (&d, false, None, None),
    ];
    let evidence = opportunities(&rows, ScopeOutcome::Complete)?;
    let intake_rows: Vec<(&ResourceKey, e04::ResourceEligibility)> = vec![
        (&a, e04::ResourceEligibility::Eligible),
        (&b, e04::ResourceEligibility::Eligible),
        (&d, e04::ResourceEligibility::Default),
    ];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        3,
    )?;
    let e07::Assessment::Assessed {
        eligible_resources,
        default_resources,
        opportunities: published,
    } = result
    else {
        return Err("complete evidence was not assessed".into());
    };
    ensure(eligible_resources == 2, "eligible resource count")?;
    ensure(default_resources == 1, "default resource count")?;
    let expected_first = if a <= b { &a } else { &b };
    let expected_second = if a <= b { &b } else { &a };
    let [first, second] = published.as_ref() else {
        return Err("expected two opportunities".into());
    };
    ensure(first.resource == *expected_first, "first tie order")?;
    ensure(second.resource == *expected_second, "second tie order")?;
    for row in &published {
        ensure(row.resource != d, "default resource excluded")?;
        ensure(row.amount == Money::new(5, Currency::USD), "amount")?;
        ensure(
            row.uncertainty == Some(Money::new(2, Currency::USD)),
            "uncertainty",
        )?;
        ensure(row.next_action == NextAction::CollectMissing, "next action")?;
        ensure(
            row.source_evidence.as_ref() == ["cost-report/verified"],
            "source evidence",
        )?;
    }
    let reversed_rows: Vec<(&ResourceKey, e04::ResourceEligibility)> = vec![
        (&b, e04::ResourceEligibility::Eligible),
        (&d, e04::ResourceEligibility::Default),
        (&a, e04::ResourceEligibility::Eligible),
    ];
    let reversed_evidence = opportunities(
        &[
            (
                &b,
                true,
                Some(Money::new(5, Currency::USD)),
                Some(Money::new(2, Currency::USD)),
            ),
            (&d, false, None, None),
            (
                &a,
                true,
                Some(Money::new(5, Currency::USD)),
                Some(Money::new(2, Currency::USD)),
            ),
        ],
        ScopeOutcome::Complete,
    )?;
    let reversed = boundary(
        &reversed_rows,
        ScopeOutcome::Complete,
        &reversed_evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        3,
    )?;
    let e07::Assessment::Assessed {
        opportunities: reversed_published,
        ..
    } = reversed
    else {
        return Err("reversed complete evidence was not assessed".into());
    };
    ensure(published == reversed_published, "input-order independence")?;
    Ok(())
}

#[test]
fn adverse_partial_scope_after_valid_case_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let evidence = opportunities(
        &[(&a, true, Some(Money::new(5, Currency::USD)), None)],
        ScopeOutcome::Complete,
    )?;
    let intake_rows = [(&a, e04::ResourceEligibility::Eligible)];
    let valid = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        5,
    )?;
    let e07::Assessment::Assessed {
        opportunities: published,
        ..
    } = valid
    else {
        return Err("valid case did not publish".into());
    };
    ensure(published.len() == 1, "covered resource published")?;
    let partial_evidence = opportunities(
        &[(&a, true, Some(Money::new(5, Currency::USD)), None)],
        ScopeOutcome::Partial,
    )?;
    let adverse = boundary(
        &intake_rows,
        ScopeOutcome::Partial,
        &partial_evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        5,
    )?;
    let e07::Assessment::NotAssessed {
        reason,
        unknown_scopes,
        ..
    } = adverse
    else {
        return Err("partial scope evidence was assessed".into());
    };
    ensure(
        reason == e07::NotAssessedReason::PartialScopeEvidence,
        "partial scope reason",
    )?;
    ensure(!unknown_scopes.is_empty(), "unknown scope explanation")?;
    ensure(
        unknown_scopes.iter().any(|scope| {
            scope.source_evidence.as_ref()
                == ["intake-scope/123456789012/us-east-1/ec2/DescribeInstances"]
                && scope.outcome == Some(ScopeOutcome::Partial)
        }),
        "partial scope details",
    )?;
    ensure(
        unknown_scopes
            .iter()
            .any(|scope| scope.resource.as_ref() == Some(&a)),
        "unknown scope resource",
    )?;
    Ok(())
}

#[test]
fn no_covered_eligible_subjects_are_not_reported_as_zero_success() -> Result<(), Box<dyn Error>> {
    let evidence = opportunities(&[], ScopeOutcome::Complete)?;
    let result = boundary(
        &[],
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        5,
    )?;
    let e07::Assessment::NotAssessed {
        reason,
        eligible_resources,
        uncovered_eligible_resources,
        default_resources,
        unknown_scopes,
        rule_skips,
    } = result
    else {
        return Err("empty coverage was reported as a completed assessment".into());
    };
    ensure(
        reason == e07::NotAssessedReason::NoCoveredEligibleSubjects,
        "no covered eligible subjects",
    )?;
    ensure(eligible_resources == 0, "eligible resource count")?;
    ensure(
        uncovered_eligible_resources == 0,
        "uncovered resource count",
    )?;
    ensure(default_resources == 0, "default resource count")?;
    ensure(unknown_scopes.is_empty(), "no unknown scopes")?;
    ensure(rule_skips.is_empty(), "no rule skips")?;
    Ok(())
}

#[test]
fn partial_opportunity_scope_keeps_only_covered_subjects_in_denominator()
-> Result<(), Box<dyn Error>> {
    let covered = key("i-00000000000000001")?;
    let uncovered = key("i-00000000000000002")?;
    let evidence = opportunities_with_scope_outcomes(
        &[
            (&covered, true, Some(Money::new(5, Currency::USD)), None),
            (&uncovered, true, Some(Money::new(3, Currency::USD)), None),
        ],
        &[ScopeOutcome::Complete, ScopeOutcome::Partial],
    )?;
    let intake_rows = [
        (&covered, e04::ResourceEligibility::Eligible),
        (&uncovered, e04::ResourceEligibility::Eligible),
    ];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        5,
    )?;
    let e07::Assessment::NotAssessed {
        reason,
        eligible_resources,
        uncovered_eligible_resources,
        unknown_scopes,
        ..
    } = result
    else {
        return Err("partial opportunity scope was assessed".into());
    };
    ensure(
        reason == e07::NotAssessedReason::PartialScopeEvidence,
        "partial scope reason",
    )?;
    ensure(eligible_resources == 1, "eligible resource count")?;
    ensure(
        uncovered_eligible_resources == 1,
        "uncovered resource count",
    )?;
    ensure(
        unknown_scopes.iter().any(|scope| {
            scope.resource.as_ref() == Some(&uncovered)
                && scope.outcome == Some(ScopeOutcome::Partial)
        }),
        "uncovered scope explanation",
    )?;
    Ok(())
}

#[test]
fn unverified_eligible_opportunity_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let evidence = opportunities(&[(&a, true, None, None)], ScopeOutcome::Complete)?;
    let intake_rows = [(&a, e04::ResourceEligibility::Eligible)];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        5,
    )?;
    let e07::Assessment::NotAssessed {
        reason,
        unknown_scopes,
        ..
    } = result
    else {
        return Err("unverified eligible opportunity was assessed".into());
    };
    ensure(
        reason == e07::NotAssessedReason::UnverifiedOpportunity,
        "unverified opportunity reason",
    )?;
    ensure(unknown_scopes.is_empty(), "no unknown scopes")?;
    Ok(())
}

#[test]
fn absent_rule_is_a_typed_error() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let evidence = opportunities(
        &[(&a, true, Some(Money::new(5, Currency::USD)), None)],
        ScopeOutcome::Complete,
    )?;
    let intake_rows = [(&a, e04::ResourceEligibility::Eligible)];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "absent",
        e06::RuleCheck::SelectedEligible,
        5,
    );
    let Err(error) = result else {
        return Err("absent rule unexpectedly assessed".into());
    };
    let resolved_error = error.downcast::<e07::Error>()?;
    ensure(
        *resolved_error == e07::Error::RuleMissing,
        "missing rule error",
    )?;
    Ok(())
}

#[test]
fn evaluated_nonmatches_remain_covered_but_do_not_publish_opportunities()
-> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let d = key("i-00000000000000002")?;
    let evidence = opportunities(
        &[
            (&a, true, Some(Money::new(5, Currency::USD)), None),
            (&d, false, None, None),
        ],
        ScopeOutcome::Complete,
    )?;
    let intake_rows = [
        (&a, e04::ResourceEligibility::Eligible),
        (&d, e04::ResourceEligibility::Default),
    ];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::EligibilityIs(e04::ResourceEligibility::Default),
        5,
    )?;
    let e07::Assessment::Assessed {
        eligible_resources,
        default_resources,
        opportunities,
    } = result
    else {
        return Err("complete rule evidence was not assessed".into());
    };
    ensure(eligible_resources == 1, "eligible resource count")?;
    ensure(default_resources == 1, "default resource count")?;
    ensure(opportunities.is_empty(), "nonmatch not published")?;
    Ok(())
}

#[test]
fn top_truncation_keeps_only_highest_amount_rows() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let b = key("i-00000000000000002")?;
    let d = key("i-00000000000000003")?;
    let evidence = opportunities(
        &[
            (&a, true, Some(Money::new(7, Currency::USD)), None),
            (&b, true, Some(Money::new(5, Currency::USD)), None),
            (&d, false, Some(Money::new(9, Currency::USD)), None),
        ],
        ScopeOutcome::Complete,
    )?;
    let intake_rows: Vec<(&ResourceKey, e04::ResourceEligibility)> = vec![
        (&a, e04::ResourceEligibility::Eligible),
        (&b, e04::ResourceEligibility::Eligible),
        (&d, e04::ResourceEligibility::Default),
    ];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        1,
    )?;
    let e07::Assessment::Assessed {
        opportunities: published,
        ..
    } = result
    else {
        return Err("complete evidence was not assessed".into());
    };
    let [opportunity] = published.as_ref() else {
        return Err("expected one truncated opportunity".into());
    };
    ensure(opportunity.resource == a, "highest amount resource")?;
    ensure(
        opportunity.amount == Money::new(7, Currency::USD),
        "highest amount",
    )?;
    ensure(opportunity.next_action == NextAction::Assess, "next action")?;
    Ok(())
}

#[test]
fn default_ineligible_rows_are_excluded_from_publication() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let d = key("i-00000000000000002")?;
    let evidence = opportunities(
        &[
            (&a, true, Some(Money::new(9, Currency::USD)), None),
            (&d, false, Some(Money::new(50, Currency::USD)), None),
        ],
        ScopeOutcome::Complete,
    )?;
    let intake_rows = [
        (&a, e04::ResourceEligibility::Eligible),
        (&d, e04::ResourceEligibility::Default),
    ];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::AnySelected,
        5,
    )?;
    let e07::Assessment::Assessed { opportunities, .. } = result else {
        return Err("complete evidence was not assessed".into());
    };
    let [opportunity] = opportunities.as_ref() else {
        return Err("expected one eligible opportunity".into());
    };
    ensure(opportunity.resource == a, "default row excluded")?;
    Ok(())
}

#[test]
fn mixed_currencies_reject_the_assessment() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let b = key("i-00000000000000002")?;
    let evidence = opportunities(
        &[
            (&a, true, Some(Money::new(5, Currency::USD)), None),
            (&b, true, Some(Money::new(5, Currency::EUR)), None),
        ],
        ScopeOutcome::Complete,
    )?;
    let intake_rows = [
        (&a, e04::ResourceEligibility::Eligible),
        (&b, e04::ResourceEligibility::Eligible),
    ];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        5,
    )?;
    let e07::Assessment::NotAssessed { reason, .. } = result else {
        return Err("mixed currencies were assessed".into());
    };
    ensure(
        reason == e07::NotAssessedReason::IncomparableOpportunityAmounts,
        "mixed currencies rejected",
    )?;
    Ok(())
}

#[test]
fn mixed_bases_reject_the_assessment() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let b = key("i-00000000000000002")?;
    let evidence = opportunities(
        &[
            (&a, true, Some(Money::new(5, Currency::USD)), None),
            (
                &b,
                true,
                Some(Money::new(5, Currency::USD)),
                Some(Money::new(1, Currency::USD)),
            ),
        ],
        ScopeOutcome::Complete,
    )?;
    let intake_rows = [
        (&a, e04::ResourceEligibility::Eligible),
        (&b, e04::ResourceEligibility::Eligible),
    ];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        5,
    )?;
    let e07::Assessment::NotAssessed { reason, .. } = result else {
        return Err("mixed bases were assessed".into());
    };
    ensure(
        reason == e07::NotAssessedReason::IncomparableOpportunityAmounts,
        "mixed bases rejected",
    )?;
    Ok(())
}

#[test]
fn held_and_suppressed_rules_keep_explanations() -> Result<(), Box<dyn Error>> {
    let held = key("i-00000000000000001")?;
    let suppressed = key("i-00000000000000002")?;
    let source = scope()?;
    let tag = Tag::new("inventory:suppress", "approved")?;
    let observation = TagObservation::new(suppressed.clone(), TagCoverage::Complete, vec![tag])?;
    let resources = [
        e04::ResourceInput {
            key: &held,
            eligibility: e04::ResourceEligibility::Eligible,
            age: e04::AgeEvidence {
                created_at_ms: None,
                evaluated_at_ms: 100,
            },
            source_scope: &source,
            tags: e04::TagEvidence::NotApplicable,
            absence: None,
            maximum_field_age_ms: 100,
        },
        e04::ResourceInput {
            key: &suppressed,
            eligibility: e04::ResourceEligibility::Eligible,
            age: e04::AgeEvidence {
                created_at_ms: Some(0),
                evaluated_at_ms: 100,
            },
            source_scope: &source,
            tags: e04::TagEvidence::Observed(&observation),
            absence: None,
            maximum_field_age_ms: 100,
        },
    ];
    let intake_scopes = [e04::ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let suppressions = [e04::SuppressionAllowance {
        tag_key: "inventory:suppress",
        tag_value: "approved",
        reason: "scheduled maintenance",
        expires_at_ms: None,
    }];
    let rules = [e06::RuleDefinition::new(
        "covered",
        "1",
        e06::RuleCheck::SelectedEligible,
    )?];
    let result = e07::assess_from_inputs(e07::ExecutiveInput {
        age_policy: e04::AgePolicy::new(0)?,
        resources: &resources,
        exclusions: &[],
        suppressions: &suppressions,
        intake_scopes: &intake_scopes,
        recommendations: &[],
        opportunity_scopes: &[],
        rules: &rules,
        rule_id: "covered",
        top: 5,
    })?;
    let e07::Assessment::NotAssessed {
        reason, rule_skips, ..
    } = result
    else {
        return Err("held or suppressed facts were treated as complete".into());
    };
    ensure(
        reason == e07::NotAssessedReason::PartialRuleEvidence,
        "partial rule evidence reason",
    )?;
    ensure(
        rule_skips
            .iter()
            .any(|skip| skip.resource == held && skip.kind == e07::RuleSkipKind::Held),
        "held rule skip",
    )?;
    ensure(
        rule_skips
            .iter()
            .any(|skip| skip.resource == suppressed && skip.kind == e07::RuleSkipKind::Suppressed),
        "suppressed rule skip",
    )?;
    Ok(())
}

#[test]
fn production_entrypoint_runs_the_full_evidence_pipeline() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let d = key("i-00000000000000002")?;
    let source = scope()?;
    let resources = [
        e04::ResourceInput {
            key: &a,
            eligibility: e04::ResourceEligibility::Eligible,
            age: e04::AgeEvidence {
                created_at_ms: Some(0),
                evaluated_at_ms: 100,
            },
            source_scope: &source,
            tags: e04::TagEvidence::NotApplicable,
            absence: None,
            maximum_field_age_ms: 100,
        },
        e04::ResourceInput {
            key: &d,
            eligibility: e04::ResourceEligibility::Default,
            age: e04::AgeEvidence {
                created_at_ms: Some(0),
                evaluated_at_ms: 100,
            },
            source_scope: &source,
            tags: e04::TagEvidence::NotApplicable,
            absence: None,
            maximum_field_age_ms: 100,
        },
    ];
    let intake_scopes = [e04::ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let recommendations = [
        e05::Recommendation {
            resource: &a,
            component: "compute",
            interval_start_ms: 10,
            interval_end_ms: 20,
            alternative_group: "candidate",
            estimate: e05::Estimate::Incremental(Money::new(5, Currency::USD)),
            verified: Some(Money::new(5, Currency::USD)),
            eligible: true,
            source_evidence: "verified-cost",
        },
        e05::Recommendation {
            resource: &d,
            component: "compute",
            interval_start_ms: 10,
            interval_end_ms: 20,
            alternative_group: "candidate",
            estimate: e05::Estimate::Incremental(Money::new(99, Currency::USD)),
            verified: Some(Money::new(99, Currency::USD)),
            eligible: false,
            source_evidence: "default-cost",
        },
    ];
    let opportunity_scopes = [
        e05::ResourceScope {
            resource: &a,
            outcome: ScopeOutcome::Complete,
            source_evidence: "inventory/complete",
        },
        e05::ResourceScope {
            resource: &d,
            outcome: ScopeOutcome::Complete,
            source_evidence: "inventory/complete",
        },
    ];
    let rules = [e06::RuleDefinition::new(
        "covered",
        "1",
        e06::RuleCheck::AnySelected,
    )?];
    let result = e07::assess_from_inputs(e07::ExecutiveInput {
        age_policy: e04::AgePolicy::new(0)?,
        resources: &resources,
        exclusions: &[],
        suppressions: &[],
        intake_scopes: &intake_scopes,
        recommendations: &recommendations,
        opportunity_scopes: &opportunity_scopes,
        rules: &rules,
        rule_id: "covered",
        top: 5,
    })?;
    let e07::Assessment::Assessed {
        eligible_resources,
        default_resources,
        opportunities,
    } = result
    else {
        return Err("complete production pipeline was not assessed".into());
    };
    ensure(eligible_resources == 1, "eligible resource count")?;
    ensure(default_resources == 1, "default resource count")?;
    let [opportunity] = opportunities.as_ref() else {
        return Err("expected one production opportunity".into());
    };
    ensure(opportunity.resource == a, "production resource")?;
    ensure(
        opportunity.source_evidence.as_ref() == ["verified-cost"],
        "production source evidence",
    )?;
    Ok(())
}

#[test]
fn zero_amount_does_not_become_an_opportunity() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let evidence = opportunities(
        &[(&a, true, Some(Money::new(0, Currency::USD)), None)],
        ScopeOutcome::Complete,
    )?;
    let intake_rows = [(&a, e04::ResourceEligibility::Eligible)];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        5,
    )?;
    let e07::Assessment::Assessed { opportunities, .. } = result else {
        return Err("verified zero did not produce an assessed view".into());
    };
    ensure(opportunities.is_empty(), "zero amount excluded")?;
    Ok(())
}

#[test]
fn equal_amount_ties_break_on_stable_resource_order() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let b = key("i-00000000000000002")?;
    let c = key("i-00000000000000003")?;
    let evidence = opportunities(
        &[
            (&c, true, Some(Money::new(5, Currency::USD)), None),
            (&b, true, Some(Money::new(5, Currency::USD)), None),
            (&a, true, Some(Money::new(5, Currency::USD)), None),
        ],
        ScopeOutcome::Complete,
    )?;
    let intake_rows: Vec<(&ResourceKey, e04::ResourceEligibility)> = vec![
        (&c, e04::ResourceEligibility::Eligible),
        (&b, e04::ResourceEligibility::Eligible),
        (&a, e04::ResourceEligibility::Eligible),
    ];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        5,
    )?;
    let e07::Assessment::Assessed { opportunities, .. } = result else {
        return Err("tied amounts were not assessed".into());
    };
    let resources: Vec<&ResourceKey> = opportunities.iter().map(|row| &row.resource).collect();
    ensure(resources == vec![&a, &b, &c], "stable resource ties")?;
    Ok(())
}

#[test]
fn truncation_bound_is_respected_exactly() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let b = key("i-00000000000000002")?;
    let c = key("i-00000000000000003")?;
    let evidence = opportunities(
        &[
            (&a, true, Some(Money::new(9, Currency::USD)), None),
            (&b, true, Some(Money::new(7, Currency::USD)), None),
            (&c, true, Some(Money::new(5, Currency::USD)), None),
        ],
        ScopeOutcome::Complete,
    )?;
    let intake_rows: Vec<(&ResourceKey, e04::ResourceEligibility)> = vec![
        (&a, e04::ResourceEligibility::Eligible),
        (&b, e04::ResourceEligibility::Eligible),
        (&c, e04::ResourceEligibility::Eligible),
    ];
    for top in 0usize..=3usize {
        let result = boundary(
            &intake_rows,
            ScopeOutcome::Complete,
            &evidence,
            "covered",
            e06::RuleCheck::SelectedEligible,
            top,
        )?;
        let e07::Assessment::Assessed { opportunities, .. } = result else {
            return Err("bound scan did not assess".into());
        };
        ensure(opportunities.len() == top, "exact truncation bound")?;
        ensure(
            opportunities.windows(2).all(|pair| match pair {
                [left, right] => left.amount.scaled_units() >= right.amount.scaled_units(),
                _ => false,
            }),
            "descending amounts",
        )?;
    }
    Ok(())
}

#[test]
fn top_beyond_the_supported_bound_is_a_typed_error() -> Result<(), Box<dyn Error>> {
    let a = key("i-00000000000000001")?;
    let evidence = opportunities(
        &[(&a, true, Some(Money::new(5, Currency::USD)), None)],
        ScopeOutcome::Complete,
    )?;
    let intake_rows = [(&a, e04::ResourceEligibility::Eligible)];
    let result = boundary(
        &intake_rows,
        ScopeOutcome::Complete,
        &evidence,
        "covered",
        e06::RuleCheck::SelectedEligible,
        e07::MAX_OPPORTUNITIES + 1,
    );
    let Err(error) = result else {
        return Err("out-of-bound top unexpectedly assessed".into());
    };
    let resolved_error = error.downcast::<e07::Error>()?;
    ensure(
        *resolved_error == e07::Error::TooManyOpportunities,
        "out-of-bound top error",
    )?;
    Ok(())
}
