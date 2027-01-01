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

use inventory_assessment::evidence::e05::{
    AssessmentError, CandidateDisposition, Estimate, Recommendation, ResourceScope,
    SuppressionReason, VerifiedTotal, deduplicate,
};
use inventory_assessment::prices::p01::{Currency, Money};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, ScopeOutcome};
use proptest::prelude::*;

fn resource(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn recommendation<'a>(
    resource: &'a ResourceKey,
    component: &'a str,
    group: &'a str,
    source: &'a str,
    amount: i128,
    basis: EstimateKind,
) -> Recommendation<'a> {
    let estimate = estimate(amount, basis);
    Recommendation {
        resource,
        component,
        interval_start_ms: 10,
        interval_end_ms: 20,
        alternative_group: group,
        estimate,
        verified: (basis != EstimateKind::Uncertain).then_some(estimate.amount()),
        eligible: true,
        source_evidence: source,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EstimateKind {
    Gross,
    Incremental,
    Uncertain,
}

fn estimate(amount: i128, basis: EstimateKind) -> Estimate {
    let money = Money::new(amount, Currency::USD);
    match basis {
        EstimateKind::Gross => Estimate::Gross(money),
        EstimateKind::Incremental => Estimate::Incremental(money),
        EstimateKind::Uncertain => Estimate::Uncertain(money),
    }
}

fn complete_scope(resource: &ResourceKey) -> [ResourceScope<'_>; 1] {
    [ResourceScope {
        resource,
        outcome: ScopeOutcome::Complete,
        source_evidence: "scope-complete",
    }]
}

fn output_budget_sources(resource: &ResourceKey, count: usize) -> Vec<String> {
    let resource_bytes = resource.account.as_str().len()
        + resource.region.as_str().len()
        + resource.kind.as_str().len()
        + resource.id.as_str().len();
    let fixed_bytes =
        count * (resource_bytes + 1 + "group".len()) + resource_bytes + "scope-complete".len();
    let source_bytes =
        (inventory_assessment::evidence::e05::MAX_OUTPUT_IDENTITY_BYTES - fixed_bytes) / 2;
    let source_length = source_bytes / count;
    let extra_bytes = source_bytes % count;
    (0..count)
        .map(|index| {
            let length = source_length + if index < extra_bytes { 1 } else { 0 };
            format!("{index:04}{}", "x".repeat(length - 4))
        })
        .collect()
}

fn budget_recommendations<'a>(
    resource: &'a ResourceKey,
    sources: &'a [String],
) -> Vec<Recommendation<'a>> {
    sources
        .iter()
        .enumerate()
        .map(|(index, source)| {
            let start = i64::try_from(index).unwrap_or(0) * 2;
            Recommendation {
                resource,
                component: "c",
                interval_start_ms: start,
                interval_end_ms: start + 1,
                alternative_group: "group",
                estimate: Estimate::Incremental(Money::new(1, Currency::USD)),
                verified: Some(Money::new(1, Currency::USD)),
                eligible: true,
                source_evidence: source,
            }
        })
        .collect()
}

#[test]
fn alternatives_are_counted_once_repeatably_and_mixed_currency_does_not_publish()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let scopes = complete_scope(&resource);
    let accepted = [
        recommendation(
            &resource,
            "compute",
            "rightsizing",
            "evidence-a",
            30,
            EstimateKind::Incremental,
        ),
        recommendation(
            &resource,
            "compute",
            "rightsizing",
            "evidence-b",
            50,
            EstimateKind::Incremental,
        ),
    ];
    let expected = deduplicate(&accepted, &scopes)?;
    assert_eq!(expected.amounts().len(), 1);
    assert_eq!(expected.amounts()[0].amount.scaled_units(), 50);
    assert_eq!(
        expected.checked_total()?,
        Some(Money::new(50, Currency::USD))
    );
    assert_eq!(
        expected.amounts()[0].incremental,
        Some(Money::new(50, Currency::USD))
    );
    assert_eq!(
        expected.amounts()[0].verified,
        VerifiedTotal::Complete(Money::new(50, Currency::USD))
    );
    assert_eq!(
        expected.amounts()[0].alternatives[1].estimate.amount(),
        Money::new(50, Currency::USD)
    );
    assert_eq!(
        expected.amounts()[0].verified,
        VerifiedTotal::Complete(Money::new(50, Currency::USD))
    );
    assert_eq!(
        expected.amounts()[0].source_evidence.as_ref(),
        &["evidence-a", "evidence-b"]
    );
    assert_eq!(expected.amounts()[0].alternatives.len(), 2);
    assert_eq!(
        expected.amounts()[0].alternatives[0].disposition,
        CandidateDisposition::Suppressed(SuppressionReason::LowerAmount)
    );
    assert_eq!(
        expected.amounts()[0].alternatives[1].disposition,
        CandidateDisposition::Selected
    );
    assert_eq!(
        expected.amounts()[0].alternatives[1].source_evidence,
        "evidence-b"
    );
    assert_eq!(
        expected.amounts()[0].alternatives[1].alternative_group,
        "rightsizing"
    );
    let swapped = [
        Recommendation {
            estimate: Estimate::Incremental(Money::new(50, Currency::USD)),
            verified: Some(Money::new(50, Currency::USD)),
            ..accepted[0]
        },
        Recommendation {
            estimate: Estimate::Incremental(Money::new(30, Currency::USD)),
            verified: Some(Money::new(30, Currency::USD)),
            ..accepted[1]
        },
    ];
    let swapped_result = deduplicate(&swapped, &scopes)?;
    assert_eq!(swapped_result.amounts()[0].amount.scaled_units(), 50);
    assert_eq!(
        swapped_result.amounts()[0].alternatives[0].disposition,
        CandidateDisposition::Selected
    );
    assert_eq!(
        swapped_result.amounts()[0].alternatives[1].disposition,
        CandidateDisposition::Suppressed(SuppressionReason::LowerAmount)
    );
    assert_ne!(swapped_result, expected);
    assert_eq!(deduplicate(&accepted, &scopes)?, expected);
    let reversed = [accepted[1], accepted[0]];
    assert_eq!(deduplicate(&reversed, &scopes)?, expected);

    let invalid = [
        recommendation(
            &resource,
            "0-storage",
            "storage-choice",
            "storage-source",
            7,
            EstimateKind::Incremental,
        ),
        recommendation(
            &resource,
            "compute",
            "rightsizing",
            "evidence-a",
            30,
            EstimateKind::Incremental,
        ),
        Recommendation {
            estimate: Estimate::Incremental(Money::new(50, Currency::EUR)),
            verified: Some(Money::new(50, Currency::EUR)),
            ..recommendation(
                &resource,
                "compute",
                "rightsizing",
                "evidence-b",
                50,
                EstimateKind::Incremental,
            )
        },
    ];
    assert_eq!(
        deduplicate(&invalid, &scopes),
        Err(AssessmentError::MixedCurrency)
    );
    let recovered = deduplicate(&accepted, &scopes)?;
    assert_eq!(recovered, expected);
    assert_eq!(
        recovered.checked_total()?,
        Some(Money::new(50, Currency::USD))
    );
    Ok(())
}

#[test]
fn conflicting_scopes_reject_in_either_order_without_poisoning_recovery()
-> Result<(), Box<dyn std::error::Error>> {
    let key = resource("i-conflict")?;
    let inputs = [recommendation(
        &key,
        "compute",
        "choice",
        "saving",
        7,
        EstimateKind::Gross,
    )];
    let complete = complete_scope(&key);
    let partial = ResourceScope {
        resource: &key,
        outcome: ScopeOutcome::Partial,
        source_evidence: "scope-partial",
    };
    for scopes in [[complete[0], partial], [partial, complete[0]]] {
        assert_eq!(
            deduplicate(&inputs, &scopes),
            Err(AssessmentError::ConflictingScope)
        );
        let recovered = deduplicate(&inputs, &complete)?;
        assert_eq!(
            recovered.amounts()[0].verified,
            VerifiedTotal::Complete(Money::new(7, Currency::USD))
        );
    }
    Ok(())
}

#[test]
fn scope_budget_applies_before_duplicate_evidence_is_collapsed()
-> Result<(), Box<dyn std::error::Error>> {
    use inventory_assessment::evidence::e05::MAX_SCOPES;

    let key = resource("i-scope-limit")?;
    let inputs = [recommendation(
        &key,
        "compute",
        "choice",
        "saving",
        7,
        EstimateKind::Gross,
    )];
    let scopes = vec![complete_scope(&key)[0]; MAX_SCOPES + 1];
    assert_eq!(
        deduplicate(&inputs, &scopes),
        Err(AssessmentError::TooManyScopes)
    );
    let accepted = deduplicate(&inputs, &scopes[..MAX_SCOPES])?;
    assert_eq!(accepted.scopes().len(), 1);
    assert_eq!(
        accepted.amounts()[0].verified,
        VerifiedTotal::Complete(Money::new(7, Currency::USD))
    );
    Ok(())
}

#[test]
fn exact_recommendation_limit_is_accepted() -> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let scopes = complete_scope(&resource);
    let recommendation = recommendation(
        &resource,
        "compute",
        "same-alternative",
        "same-source",
        7,
        EstimateKind::Incremental,
    );
    let recommendations =
        vec![recommendation; inventory_assessment::evidence::e05::MAX_RECOMMENDATIONS];
    let result = deduplicate(&recommendations, &scopes)?;
    assert_eq!(result.amounts().len(), 1);
    assert_eq!(result.amounts()[0].amount.scaled_units(), 7);
    let oversized =
        vec![recommendation; inventory_assessment::evidence::e05::MAX_RECOMMENDATIONS + 1];
    assert_eq!(
        deduplicate(&oversized, &scopes),
        Err(AssessmentError::TooManyRecommendations)
    );
    Ok(())
}

#[test]
fn independent_components_add_and_partial_scope_keeps_verification_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let recommendations = [
        recommendation(
            &resource,
            "compute",
            "compute-alt",
            "compute-source",
            40,
            EstimateKind::Gross,
        ),
        recommendation(
            &resource,
            "license",
            "license-alt",
            "license-source",
            25,
            EstimateKind::Incremental,
        ),
    ];
    let complete = complete_scope(&resource);
    let result = deduplicate(&recommendations, &complete)?;
    assert_eq!(result.amounts().len(), 2);
    assert_eq!(result.amounts()[0].component, "compute");
    assert_eq!(result.amounts()[0].amount.scaled_units(), 40);
    assert_eq!(
        result.amounts()[0].gross,
        Some(Money::new(40, Currency::USD))
    );
    assert_eq!(result.amounts()[0].incremental, None);
    assert_eq!(result.amounts()[0].uncertain, None);
    assert_eq!(
        result.amounts()[0].source_evidence.as_ref(),
        &["compute-source"]
    );
    assert_eq!(result.amounts()[1].component, "license");
    assert_eq!(result.amounts()[1].amount.scaled_units(), 25);
    assert_eq!(
        result.amounts()[1].incremental,
        Some(Money::new(25, Currency::USD))
    );
    assert_eq!(result.amounts()[1].gross, None);
    assert_eq!(result.amounts()[1].uncertain, None);
    assert_eq!(
        result.amounts()[1].source_evidence.as_ref(),
        &["license-source"]
    );
    assert_eq!(result.checked_total(), Err(AssessmentError::MixedBasis));
    let basis_totals = result.checked_basis_totals()?;
    assert_eq!(basis_totals.gross, Some(Money::new(40, Currency::USD)));
    assert_eq!(
        basis_totals.incremental,
        Some(Money::new(25, Currency::USD))
    );
    assert_eq!(basis_totals.uncertain, None);
    assert_eq!(
        basis_totals.verified_gross,
        Some(VerifiedTotal::Complete(Money::new(40, Currency::USD)))
    );
    assert_eq!(
        basis_totals.verified_incremental,
        Some(VerifiedTotal::Complete(Money::new(25, Currency::USD)))
    );
    assert_eq!(basis_totals.verified_uncertain, None);
    assert_eq!(
        result.amounts()[0].verified,
        VerifiedTotal::Complete(Money::new(40, Currency::USD))
    );
    assert_eq!(
        result.amounts()[1].verified,
        VerifiedTotal::Complete(Money::new(25, Currency::USD))
    );
    let same_basis = [
        Recommendation {
            estimate: Estimate::Incremental(Money::new(40, Currency::USD)),
            ..recommendations[0]
        },
        recommendations[1],
    ];
    let recovered = deduplicate(&same_basis, &complete)?;
    assert_eq!(
        recovered.checked_total()?,
        Some(Money::new(65, Currency::USD))
    );

    let unverified = [Recommendation {
        verified: None,
        ..recommendations[0]
    }];
    let unverified_result = deduplicate(&unverified, &complete)?;
    assert_eq!(
        unverified_result.amounts()[0].verified,
        VerifiedTotal::Incomplete
    );
    let verified_zero = [Recommendation {
        estimate: Estimate::Gross(Money::new(0, Currency::USD)),
        verified: Some(Money::new(0, Currency::USD)),
        ..recommendations[0]
    }];
    let verified_zero_result = deduplicate(&verified_zero, &complete)?;
    assert_eq!(
        verified_zero_result.amounts()[0].verified,
        VerifiedTotal::Complete(Money::new(0, Currency::USD))
    );
    assert_ne!(
        unverified_result.amounts()[0].verified,
        verified_zero_result.amounts()[0].verified
    );
    assert_eq!(deduplicate(&[], &[])?.checked_total()?, None);
    let uncertain_but_marked_verified = [Recommendation {
        estimate: Estimate::Uncertain(Money::new(12, Currency::USD)),
        verified: Some(Money::new(12, Currency::USD)),
        ..recommendations[0]
    }];
    let uncertain_result = deduplicate(&uncertain_but_marked_verified, &complete)?;
    assert_eq!(
        uncertain_result.amounts()[0].uncertain,
        Some(Money::new(12, Currency::USD))
    );
    assert_eq!(
        uncertain_result.amounts()[0].verified,
        VerifiedTotal::Incomplete
    );
    assert_eq!(deduplicate(&[], &[])?.checked_total()?, None);

    let partial = [ResourceScope {
        resource: &resource,
        outcome: ScopeOutcome::Partial,
        source_evidence: "scope-partial",
    }];
    let resolved_result = deduplicate(&recommendations, &partial)?;
    assert_eq!(resolved_result.unknown_scopes().len(), 1);
    assert_eq!(
        resolved_result.unknown_scopes()[0].source_evidence.as_ref(),
        &["scope-partial"]
    );
    assert!(
        resolved_result
            .amounts()
            .iter()
            .all(|amount| amount.verified == VerifiedTotal::Incomplete)
    );
    Ok(())
}

#[test]
fn checked_total_rejects_mixed_basis_and_keeps_basis_totals_independent()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let recommendations = [
        recommendation(
            &resource,
            "compute",
            "compute-choice",
            "compute-source",
            40,
            EstimateKind::Gross,
        ),
        Recommendation {
            estimate: Estimate::Breakdown {
                gross: Money::new(90, Currency::USD),
                incremental: Money::new(60, Currency::USD),
                uncertain: Money::new(10, Currency::USD),
            },
            verified: Some(Money::new(60, Currency::USD)),
            ..recommendation(
                &resource,
                "license",
                "license-choice",
                "license-source",
                60,
                EstimateKind::Incremental,
            )
        },
    ];
    let result = deduplicate(&recommendations, &complete_scope(&resource))?;
    assert_eq!(result.checked_total(), Err(AssessmentError::MixedBasis));
    let totals = result.checked_basis_totals()?;
    assert_eq!(totals.gross, Some(Money::new(130, Currency::USD)));
    assert_eq!(totals.incremental, Some(Money::new(60, Currency::USD)));
    assert_eq!(totals.uncertain, Some(Money::new(10, Currency::USD)));
    assert_eq!(totals.verified_gross, Some(VerifiedTotal::Incomplete));
    assert_eq!(
        totals.verified_incremental,
        Some(VerifiedTotal::Complete(Money::new(60, Currency::USD)))
    );
    assert_eq!(totals.verified_uncertain, Some(VerifiedTotal::Incomplete));
    Ok(())
}

#[test]
fn breakdown_preserves_distinct_proposed_and_verified_amounts_when_selecting()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let scopes = complete_scope(&resource);
    let breakdown = Recommendation {
        estimate: Estimate::Breakdown {
            gross: Money::new(120, Currency::USD),
            incremental: Money::new(100, Currency::USD),
            uncertain: Money::new(20, Currency::USD),
        },
        verified: Some(Money::new(80, Currency::USD)),
        ..recommendation(
            &resource,
            "compute",
            "rightsizing",
            "selected-breakdown",
            100,
            EstimateKind::Incremental,
        )
    };
    let higher_gross_lower_verified = Recommendation {
        estimate: Estimate::Gross(Money::new(150, Currency::USD)),
        verified: Some(Money::new(70, Currency::USD)),
        source_evidence: "higher-gross",
        ..breakdown
    };
    let result = deduplicate(&[higher_gross_lower_verified, breakdown], &scopes)?;
    let selected = &result.amounts()[0];
    assert_eq!(selected.amount, Money::new(100, Currency::USD));
    assert_eq!(selected.gross, Some(Money::new(120, Currency::USD)));
    assert_eq!(selected.incremental, Some(Money::new(100, Currency::USD)));
    assert_eq!(selected.uncertain, Some(Money::new(20, Currency::USD)));
    assert_eq!(
        selected.verified,
        VerifiedTotal::Complete(Money::new(80, Currency::USD))
    );
    assert_eq!(selected.alternatives[0].source_evidence, "higher-gross");
    assert_eq!(
        selected.alternatives[0].estimate,
        higher_gross_lower_verified.estimate
    );
    assert_eq!(
        selected.alternatives[0].verified,
        higher_gross_lower_verified.verified
    );
    assert_eq!(
        selected.alternatives[0].disposition,
        CandidateDisposition::Suppressed(SuppressionReason::LowerAmount)
    );
    assert_eq!(
        selected.alternatives[1].source_evidence,
        "selected-breakdown"
    );
    assert_eq!(selected.alternatives[1].estimate, breakdown.estimate);
    assert_eq!(selected.alternatives[1].verified, breakdown.verified);
    assert_eq!(
        selected.alternatives[1].disposition,
        CandidateDisposition::Selected
    );
    assert_eq!(selected.amount, selected.alternatives[1].estimate.amount());
    Ok(())
}

#[test]
fn checked_total_adjacent_groups_and_unobserved_resources() -> Result<(), Box<dyn std::error::Error>>
{
    let resource = resource("i-0abc123")?;
    let adjacent = [
        Recommendation {
            interval_start_ms: 10,
            interval_end_ms: 20,
            ..recommendation(
                &resource,
                "compute",
                "choice",
                "first",
                30,
                EstimateKind::Incremental,
            )
        },
        Recommendation {
            interval_start_ms: 20,
            interval_end_ms: 30,
            ..recommendation(
                &resource,
                "compute",
                "choice",
                "second",
                50,
                EstimateKind::Incremental,
            )
        },
    ];
    let result = deduplicate(&adjacent, &complete_scope(&resource))?;
    assert_eq!(result.amounts().len(), 2);
    assert_eq!(result.checked_total()?, Some(Money::new(80, Currency::USD)));

    let unobserved = deduplicate(
        &[recommendation(
            &resource,
            "compute",
            "choice",
            "source",
            40,
            EstimateKind::Incremental,
        )],
        &[],
    )?;
    assert_eq!(unobserved.amounts()[0].verified, VerifiedTotal::Incomplete);
    assert_eq!(unobserved.unknown_scopes().len(), 1);
    Ok(())
}

#[test]
fn exact_total_recovers_from_either_intermediate_overflow() -> Result<(), Box<dyn std::error::Error>>
{
    let key = resource("i-first")?;
    for (initial, extra) in [(i128::MAX, 1), (i128::MIN, -1)] {
        let mut inputs = [
            recommendation(&key, "a", "choice", "start", initial, EstimateKind::Gross),
            recommendation(&key, "b", "choice", "extra", extra, EstimateKind::Gross),
            recommendation(&key, "c", "choice", "credit", -extra, EstimateKind::Gross),
        ];
        for _ in 0..2 {
            let result = deduplicate(&inputs, &complete_scope(&key))?;
            assert_eq!(
                result.checked_total()?,
                Some(Money::new(initial, Currency::USD))
            );
            inputs.reverse();
        }
    }
    Ok(())
}

#[test]
fn same_alternative_on_distinct_resources_is_additive() -> Result<(), Box<dyn std::error::Error>> {
    let first = resource("i-first")?;
    let second = resource("i-second")?;
    let inputs = [
        recommendation(&first, "compute", "choice", "one", 7, EstimateKind::Gross),
        recommendation(&second, "compute", "choice", "one", 7, EstimateKind::Gross),
    ];
    let scopes = [complete_scope(&first)[0], complete_scope(&second)[0]];
    let result = deduplicate(&inputs, &scopes)?;
    assert_eq!(result.checked_total()?, Some(Money::new(14, Currency::USD)));
    assert_eq!(result.amounts().len(), 2);
    assert!(
        result
            .amounts()
            .iter()
            .any(|amount| amount.resource == first)
    );
    assert!(
        result
            .amounts()
            .iter()
            .any(|amount| amount.resource == second)
    );
    Ok(())
}

#[test]
fn checked_total_rejects_currency_mismatch_and_overflow_without_partial_total()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let scopes = complete_scope(&resource);
    let independent = [
        recommendation(
            &resource,
            "compute",
            "compute-choice",
            "compute",
            40,
            EstimateKind::Incremental,
        ),
        Recommendation {
            estimate: Estimate::Incremental(Money::new(25, Currency::EUR)),
            verified: Some(Money::new(25, Currency::EUR)),
            ..recommendation(
                &resource,
                "license",
                "license-choice",
                "license",
                25,
                EstimateKind::Incremental,
            )
        },
    ];
    let assessment = deduplicate(&independent, &scopes)?;
    assert_eq!(assessment.amounts().len(), 2);
    assert_eq!(
        assessment.checked_total(),
        Err(AssessmentError::MixedCurrency)
    );

    let overflowing = [
        recommendation(
            &resource,
            "compute",
            "compute-choice",
            "max",
            i128::MAX,
            EstimateKind::Incremental,
        ),
        recommendation(
            &resource,
            "license",
            "license-choice",
            "one",
            1,
            EstimateKind::Incremental,
        ),
    ];
    let resolved_assessment = deduplicate(&overflowing, &scopes)?;
    assert_eq!(
        resolved_assessment.checked_total(),
        Err(AssessmentError::Overflow)
    );

    let mixed_currency_and_overflow = [
        recommendation(
            &resource,
            "a",
            "a-choice",
            "a-source",
            i128::MAX,
            EstimateKind::Incremental,
        ),
        recommendation(
            &resource,
            "b",
            "b-choice",
            "b-source",
            1,
            EstimateKind::Incremental,
        ),
        Recommendation {
            estimate: Estimate::Incremental(Money::new(1, Currency::EUR)),
            verified: Some(Money::new(1, Currency::EUR)),
            ..recommendation(
                &resource,
                "c",
                "c-choice",
                "c-source",
                1,
                EstimateKind::Incremental,
            )
        },
    ];
    let resolved_assessment = deduplicate(&mixed_currency_and_overflow, &scopes)?;
    assert_eq!(resolved_assessment.amounts().len(), 3);
    assert_eq!(
        resolved_assessment.checked_total(),
        Err(AssessmentError::MixedCurrency)
    );
    Ok(())
}

#[test]
fn gross_uncertain_and_verified_currency_mismatches_are_rejected_independently()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let scopes = complete_scope(&resource);
    let matching = Recommendation {
        estimate: Estimate::Breakdown {
            gross: Money::new(120, Currency::USD),
            incremental: Money::new(100, Currency::USD),
            uncertain: Money::new(20, Currency::USD),
        },
        verified: Some(Money::new(80, Currency::USD)),
        ..recommendation(
            &resource,
            "compute",
            "rightsizing",
            "matching-currencies",
            100,
            EstimateKind::Incremental,
        )
    };
    let gross_mismatch = [Recommendation {
        estimate: Estimate::Breakdown {
            gross: Money::new(120, Currency::EUR),
            incremental: Money::new(100, Currency::USD),
            uncertain: Money::new(20, Currency::USD),
        },
        ..matching
    }];
    assert_eq!(
        deduplicate(&gross_mismatch, &scopes),
        Err(AssessmentError::MixedCurrency)
    );

    let uncertain_mismatch = [Recommendation {
        estimate: Estimate::Breakdown {
            gross: Money::new(120, Currency::USD),
            incremental: Money::new(100, Currency::USD),
            uncertain: Money::new(20, Currency::EUR),
        },
        ..matching
    }];
    assert_eq!(
        deduplicate(&uncertain_mismatch, &scopes),
        Err(AssessmentError::MixedCurrency)
    );

    let verified_mismatch = [Recommendation {
        verified: Some(Money::new(80, Currency::EUR)),
        ..matching
    }];
    assert_eq!(
        deduplicate(&verified_mismatch, &scopes),
        Err(AssessmentError::MixedCurrency)
    );
    Ok(())
}

#[test]
fn compatible_overlaps_merge_transitively_and_adjacent_intervals_add()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let scopes = complete_scope(&resource);
    let first = recommendation(
        &resource,
        "compute",
        "rightsizing",
        "first",
        30,
        EstimateKind::Incremental,
    );
    let overlapping = Recommendation {
        interval_start_ms: 15,
        interval_end_ms: 25,
        ..recommendation(
            &resource,
            "compute",
            "rightsizing",
            "second",
            50,
            EstimateKind::Incremental,
        )
    };
    let compatible = deduplicate(&[first, overlapping], &scopes)?;
    assert_eq!(compatible.amounts().len(), 1);
    assert_eq!(compatible.amounts()[0].interval_start_ms, 10);
    assert_eq!(compatible.amounts()[0].interval_end_ms, 25);
    assert_eq!(compatible.amounts()[0].amount.scaled_units(), 50);
    assert_eq!(
        compatible.amounts()[0].alternatives[1].source_evidence,
        "second"
    );
    assert_eq!(
        compatible.amounts()[0].alternatives[1].disposition,
        CandidateDisposition::Selected
    );
    let transitive = Recommendation {
        interval_start_ms: 22,
        interval_end_ms: 28,
        ..recommendation(
            &resource,
            "compute",
            "rightsizing",
            "third",
            60,
            EstimateKind::Incremental,
        )
    };
    let overlapping_result = deduplicate(&[first, overlapping, transitive], &scopes)?;
    assert_eq!(overlapping_result.amounts().len(), 1);
    assert_eq!(overlapping_result.amounts()[0].interval_start_ms, 10);
    assert_eq!(overlapping_result.amounts()[0].interval_end_ms, 28);
    assert_eq!(overlapping_result.amounts()[0].source_evidence.len(), 3);
    assert_eq!(overlapping_result.amounts()[0].amount.scaled_units(), 60);
    assert_eq!(
        overlapping_result.amounts()[0].alternatives[2].disposition,
        CandidateDisposition::Selected
    );
    let reversed_chain = [transitive, overlapping, first];
    assert_eq!(deduplicate(&reversed_chain, &scopes)?, overlapping_result);
    let permuted_chain = [overlapping, transitive, first];
    assert_eq!(deduplicate(&permuted_chain, &scopes)?, overlapping_result);

    let different_group_same_interval = recommendation(
        &resource,
        "compute",
        "another-group",
        "other",
        10,
        EstimateKind::Incremental,
    );
    assert_eq!(
        deduplicate(&[first, different_group_same_interval], &scopes),
        Err(AssessmentError::OverlappingIntervals)
    );

    let adjacent = Recommendation {
        interval_start_ms: 20,
        interval_end_ms: 30,
        ..recommendation(
            &resource,
            "compute",
            "rightsizing",
            "second",
            50,
            EstimateKind::Incremental,
        )
    };
    let result = deduplicate(&[first, adjacent], &scopes)?;
    assert_eq!(result.amounts().len(), 2);
    assert_eq!(result.amounts()[0].amount.scaled_units(), 30);
    assert_eq!(result.amounts()[1].amount.scaled_units(), 50);
    assert_eq!(
        result.amounts()[0].alternatives[0].disposition,
        CandidateDisposition::Selected
    );
    assert_eq!(
        result.amounts()[1].alternatives[0].disposition,
        CandidateDisposition::Selected
    );
    assert_eq!(result.checked_total()?, Some(Money::new(80, Currency::USD)));
    Ok(())
}

#[test]
fn a_shared_source_preserves_each_original_window_but_not_exact_replays()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let scopes = complete_scope(&resource);
    let low = recommendation(
        &resource,
        "compute",
        "choice",
        "shared",
        30,
        EstimateKind::Gross,
    );
    let high = Recommendation {
        interval_start_ms: 15,
        interval_end_ms: 25,
        estimate: Estimate::Gross(Money::new(50, Currency::USD)),
        verified: Some(Money::new(50, Currency::USD)),
        ..low
    };
    let same_window = Recommendation {
        estimate: Estimate::Gross(Money::new(35, Currency::USD)),
        verified: Some(Money::new(35, Currency::USD)),
        ..low
    };
    let result = deduplicate(&[high, low, high, same_window], &scopes)?;
    assert_eq!(result, deduplicate(&[same_window, high, low], &scopes)?);
    let bucket = &result.amounts()[0];
    assert_eq!((bucket.interval_start_ms, bucket.interval_end_ms), (10, 25));
    assert_eq!(bucket.amount.scaled_units(), 50);
    assert_eq!(bucket.source_evidence.as_ref(), &["shared"]);
    let values = bucket
        .alternatives
        .iter()
        .map(|item| {
            (
                item.interval_start_ms,
                item.interval_end_ms,
                item.estimate.amount().scaled_units(),
                item.disposition,
            )
        })
        .collect::<Vec<_>>();
    let suppressed = CandidateDisposition::Suppressed(SuppressionReason::LowerAmount);
    assert_eq!(
        values,
        [
            (10, 20, 30, suppressed),
            (10, 20, 35, suppressed),
            (15, 25, 50, CandidateDisposition::Selected)
        ]
    );
    Ok(())
}

#[test]
fn selection_explanations_follow_verified_eligibility_basis_and_tie_precedence()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let scopes = complete_scope(&resource);

    let eligible_unverified = Recommendation {
        verified: None,
        ..recommendation(
            &resource,
            "verification",
            "verification-priority",
            "eligible-unverified",
            10,
            EstimateKind::Gross,
        )
    };
    let ineligible_verified = Recommendation {
        eligible: false,
        source_evidence: "ineligible-verified",
        ..recommendation(
            &resource,
            "verification",
            "verification-priority",
            "ineligible-verified",
            10,
            EstimateKind::Gross,
        )
    };
    let verification_priority = deduplicate(&[eligible_unverified, ineligible_verified], &scopes)?;
    assert_eq!(
        verification_priority,
        deduplicate(&[ineligible_verified, eligible_unverified], &scopes)?
    );
    assert_eq!(verification_priority.amounts().len(), 1);
    let alternatives = &verification_priority.amounts()[0].alternatives;
    assert_eq!(alternatives.len(), 2);
    assert_eq!(alternatives[0].source_evidence, "eligible-unverified");
    assert_eq!(alternatives[0].verified, None);
    assert!(alternatives[0].eligible);
    assert_eq!(
        alternatives[0].disposition,
        CandidateDisposition::Suppressed(SuppressionReason::LessVerified)
    );
    assert_eq!(alternatives[1].source_evidence, "ineligible-verified");
    assert_eq!(
        alternatives[1].verified,
        Some(Money::new(10, Currency::USD))
    );
    assert!(!alternatives[1].eligible);
    assert_eq!(alternatives[1].disposition, CandidateDisposition::Selected);
    assert_eq!(
        verification_priority.amounts()[0].amount,
        Money::new(10, Currency::USD)
    );
    assert_eq!(verification_priority.amounts()[0].eligible, false);
    assert_eq!(
        verification_priority.amounts()[0].verified,
        VerifiedTotal::Complete(Money::new(10, Currency::USD))
    );

    let breakdown = Recommendation {
        estimate: Estimate::Breakdown {
            gross: Money::new(120, Currency::USD),
            incremental: Money::new(100, Currency::USD),
            uncertain: Money::new(20, Currency::USD),
        },
        verified: Some(Money::new(100, Currency::USD)),
        ..recommendation(
            &resource,
            "breakdown",
            "breakdown-priority",
            "breakdown",
            100,
            EstimateKind::Incremental,
        )
    };
    let incremental = recommendation(
        &resource,
        "breakdown",
        "breakdown-priority",
        "incremental",
        100,
        EstimateKind::Incremental,
    );
    let breakdown_priority = deduplicate(&[incremental, breakdown], &scopes)?;
    assert_eq!(
        breakdown_priority,
        deduplicate(&[breakdown, incremental], &scopes)?
    );
    assert_eq!(breakdown_priority.amounts().len(), 1);
    let alternatives_ref = &breakdown_priority.amounts()[0].alternatives;
    assert_eq!(alternatives_ref.len(), 2);
    assert_eq!(alternatives_ref[0].source_evidence, "breakdown");
    assert_eq!(
        alternatives_ref[0].disposition,
        CandidateDisposition::Selected
    );
    assert_eq!(alternatives_ref[1].source_evidence, "incremental");
    assert_eq!(
        alternatives_ref[0].verified,
        Some(Money::new(100, Currency::USD))
    );
    assert!(alternatives_ref[0].eligible);
    assert_eq!(
        alternatives_ref[1].verified,
        Some(Money::new(100, Currency::USD))
    );
    assert!(alternatives_ref[1].eligible);
    assert_eq!(
        alternatives_ref[1].disposition,
        CandidateDisposition::Suppressed(SuppressionReason::LowerBasisRank)
    );
    assert_eq!(
        breakdown_priority.amounts()[0].amount,
        Money::new(100, Currency::USD)
    );
    assert_eq!(
        breakdown_priority.amounts()[0].gross,
        Some(Money::new(120, Currency::USD))
    );
    assert_eq!(
        breakdown_priority.amounts()[0].incremental,
        Some(Money::new(100, Currency::USD))
    );
    assert_eq!(
        breakdown_priority.amounts()[0].uncertain,
        Some(Money::new(20, Currency::USD))
    );
    assert_eq!(
        breakdown_priority.amounts()[0].verified,
        VerifiedTotal::Complete(Money::new(100, Currency::USD))
    );

    let gross = Recommendation {
        verified: None,
        ..recommendation(
            &resource,
            "basis",
            "gross-priority",
            "gross",
            100,
            EstimateKind::Gross,
        )
    };
    let uncertain = recommendation(
        &resource,
        "basis",
        "gross-priority",
        "uncertain",
        100,
        EstimateKind::Uncertain,
    );
    let gross_priority = deduplicate(&[uncertain, gross], &scopes)?;
    assert_eq!(gross_priority, deduplicate(&[gross, uncertain], &scopes)?);
    assert_eq!(gross_priority.amounts().len(), 1);
    let alternatives_ref = &gross_priority.amounts()[0].alternatives;
    assert_eq!(alternatives_ref.len(), 2);
    assert_eq!(alternatives_ref[0].source_evidence, "gross");
    assert_eq!(alternatives_ref[0].verified, None);
    assert!(alternatives_ref[0].eligible);
    assert_eq!(
        alternatives_ref[0].disposition,
        CandidateDisposition::Selected
    );
    assert_eq!(alternatives_ref[1].source_evidence, "uncertain");
    assert_eq!(alternatives_ref[1].verified, None);
    assert!(alternatives_ref[1].eligible);
    assert_eq!(
        alternatives_ref[1].disposition,
        CandidateDisposition::Suppressed(SuppressionReason::LowerBasisRank)
    );
    assert_eq!(
        gross_priority.amounts()[0].amount,
        Money::new(100, Currency::USD)
    );
    assert_eq!(
        gross_priority.amounts()[0].gross,
        Some(Money::new(100, Currency::USD))
    );
    assert_eq!(gross_priority.amounts()[0].uncertain, None);
    assert_eq!(
        gross_priority.amounts()[0].verified,
        VerifiedTotal::Incomplete
    );

    let later_source = recommendation(
        &resource,
        "ties",
        "tie-order",
        "z-source",
        50,
        EstimateKind::Incremental,
    );
    let earlier_source = recommendation(
        &resource,
        "ties",
        "tie-order",
        "a-source",
        50,
        EstimateKind::Incremental,
    );
    let tie_order = deduplicate(&[later_source, earlier_source], &scopes)?;
    assert_eq!(
        tie_order,
        deduplicate(&[earlier_source, later_source], &scopes)?
    );
    assert_eq!(tie_order.amounts().len(), 1);
    let alternatives_ref = &tie_order.amounts()[0].alternatives;
    assert_eq!(alternatives_ref[0].source_evidence, "a-source");
    assert_eq!(
        alternatives_ref[0].disposition,
        CandidateDisposition::Selected
    );
    assert_eq!(alternatives_ref[1].source_evidence, "z-source");
    assert_eq!(
        alternatives_ref[1].disposition,
        CandidateDisposition::Suppressed(SuppressionReason::TieBreak)
    );
    Ok(())
}

#[test]
fn eligibility_precedes_amount_for_verified_candidates_but_amount_still_breaks_eligible_ties()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let scopes = complete_scope(&resource);
    let default_high = Recommendation {
        eligible: false,
        ..recommendation(
            &resource,
            "compute",
            "choice",
            "default-high",
            60,
            EstimateKind::Incremental,
        )
    };
    let eligible_low = recommendation(
        &resource,
        "compute",
        "choice",
        "eligible-low",
        40,
        EstimateKind::Incremental,
    );
    let eligible_high = recommendation(
        &resource,
        "compute",
        "choice",
        "eligible-high",
        50,
        EstimateKind::Incremental,
    );
    let recommendations = [default_high, eligible_low, eligible_high];
    let result = deduplicate(&recommendations, &scopes)?;
    let selected = &result.amounts()[0];

    assert_eq!(result.amounts().len(), 1);
    assert_eq!(selected.amount, Money::new(50, Currency::USD));
    assert!(selected.eligible);
    assert_eq!(
        selected.verified,
        VerifiedTotal::Complete(Money::new(50, Currency::USD))
    );
    assert_eq!(
        selected
            .alternatives
            .iter()
            .find(|alternative| alternative.source_evidence == "default-high")
            .map(|alternative| alternative.disposition),
        Some(CandidateDisposition::Suppressed(
            SuppressionReason::Ineligible
        ))
    );
    assert_eq!(
        selected
            .alternatives
            .iter()
            .find(|alternative| alternative.source_evidence == "eligible-low")
            .map(|alternative| alternative.disposition),
        Some(CandidateDisposition::Suppressed(
            SuppressionReason::LowerAmount
        ))
    );
    assert_eq!(
        selected
            .alternatives
            .iter()
            .find(|alternative| alternative.source_evidence == "eligible-high")
            .map(|alternative| alternative.disposition),
        Some(CandidateDisposition::Selected)
    );
    let reversed = [eligible_high, eligible_low, default_high];
    assert_eq!(deduplicate(&reversed, &scopes)?, result);
    Ok(())
}

#[test]
fn equal_candidates_use_stable_source_tie_order() -> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let scopes = complete_scope(&resource);
    let later_source = recommendation(
        &resource,
        "compute",
        "choice",
        "z-source",
        50,
        EstimateKind::Incremental,
    );
    let earlier_source = recommendation(
        &resource,
        "compute",
        "choice",
        "a-source",
        50,
        EstimateKind::Incremental,
    );
    let result = deduplicate(&[later_source, earlier_source], &scopes)?;
    let reversed = deduplicate(&[earlier_source, later_source], &scopes)?;
    assert_eq!(result, reversed);
    assert_eq!(
        result.amounts()[0].alternatives[0].source_evidence,
        "a-source"
    );
    assert_eq!(
        result.amounts()[0].alternatives[0].disposition,
        CandidateDisposition::Selected
    );
    assert_eq!(
        result.amounts()[0].alternatives[1].disposition,
        CandidateDisposition::Suppressed(SuppressionReason::TieBreak)
    );
    Ok(())
}

#[test]
fn eligibility_is_not_collapsed_into_a_single_resource_flag()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let scopes = complete_scope(&resource);
    let recommendations = [
        recommendation(
            &resource,
            "compute",
            "eligible-choice",
            "eligible-source",
            40,
            EstimateKind::Incremental,
        ),
        Recommendation {
            component: "license",
            eligible: false,
            estimate: Estimate::Incremental(Money::new(25, Currency::USD)),
            ..recommendation(
                &resource,
                "license",
                "default-choice",
                "default-source",
                25,
                EstimateKind::Incremental,
            )
        },
    ];
    let result = deduplicate(&recommendations, &scopes)?;
    assert_eq!(result.amounts().len(), 2);
    assert!(result.amounts()[0].eligible);
    assert!(!result.amounts()[1].eligible);
    assert_eq!(
        result.amounts()[0].source_evidence.as_ref(),
        &["eligible-source"]
    );
    assert_eq!(
        result.amounts()[1].source_evidence.as_ref(),
        &["default-source"]
    );
    Ok(())
}

#[test]
fn output_identity_budget_accepts_exact_limit_and_rejects_the_next_row()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("i-0abc123")?;
    let scopes = complete_scope(&resource);
    let exact_sources = output_budget_sources(&resource, 512);
    let exact = budget_recommendations(&resource, &exact_sources);
    assert_eq!(deduplicate(&exact, &scopes)?.amounts().len(), exact.len());

    let mut oversized_sources = exact_sources;
    oversized_sources.push("next-source".to_owned());
    let oversized = budget_recommendations(&resource, &oversized_sources);
    assert_eq!(
        deduplicate(&oversized, &scopes),
        Err(AssessmentError::OutputTooLarge)
    );
    Ok(())
}

proptest! {
    #[test]
    fn two_alternatives_select_the_best_once_independent_of_input_order(left in -1_000_000i128..1_000_000, right in -1_000_000i128..1_000_000) {
        let resource = resource("i-0abc123").expect("valid resource fixture");
        let recommendations = [
            recommendation(&resource, "compute", "choice", "first", left, EstimateKind::Incremental),
            recommendation(&resource, "compute", "choice", "second", right, EstimateKind::Incremental),
        ];
        let scopes = complete_scope(&resource);
        let assessment = deduplicate(&recommendations, &scopes).expect("same-currency amounts fit");
        prop_assert_eq!(assessment.amounts().len(), 1);
        prop_assert_eq!(assessment.amounts()[0].amount.scaled_units(), left.max(right));
        let reversed = [recommendations[1], recommendations[0]];
        prop_assert_eq!(deduplicate(&reversed, &scopes).expect("same-currency amounts fit"), assessment);
    }
}
