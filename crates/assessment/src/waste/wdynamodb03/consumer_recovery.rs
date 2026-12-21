use crate::report::csv::savings::{BillingPeriod, SAVINGS_CSV_HEADER};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(30303),
        ..ProptestConfig::default()
    })]

    #[test]
    fn bounded_billing_pricing_matches_independent_consumer_oracle(
        billing_delta in 10i128..=100,
    ) {
        let input = billing_input("tbl-0abc1234", billing_delta);
        let expected = format!(
            "{SAVINGS_CSV_HEADER}123456789012,0.000{billing_delta:03},USD,monthly,known\r\n"
        );
        prop_assert_eq!(consumer::project(input, Some(1), true), Ok(expected));
    }
}

#[test]
fn priced_billing_projects_a_known_savings_row() -> Result<(), String> {
    let csv = consumer::project(billing_input("tbl-0abc1234", 50), Some(1), true)
        .map_err(|error| format!("priced billing subject should project: {error}"))?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.000050,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn monthly_only_projection_rejects_annual_labeling() -> Result<(), String> {
    let result = consumer::project_with_billing_period(
        billing_input("tbl-0abc1234", 50),
        Some(1),
        true,
        "USD",
        BillingPeriod::Annual,
    );
    let error = match result {
        Err(error) => error,
        Ok(_) => return Err("monthly savings were labeled annually".to_string()),
    };
    assert!(error.contains("DynamoDB savings are monthly"));
    Ok(())
}

#[test]
fn deployed_same_table_dual_ids_keep_unresolved_premium_unknown() -> Result<(), String> {
    let subject = "tbl-0abc1234";
    let premium = premium_input(subject, 2);
    let billing = billing_input(subject, 50);
    let premium_finding = consumer::dynamo_finding_for_input(&premium)
        .map_err(|error| format!("premium finding construction failed: {error}"))?;
    let billing_finding = consumer::dynamo_finding_for_input(&billing)
        .map_err(|error| format!("billing finding construction failed: {error}"))?;
    // A neighboring DynamoDB policy's same-table finding is present in the
    // same report view, but must never be reclassified as a wdynamodb03 result.
    let neighboring_finding = consumer::dynamo_finding_version(
        b"wdynamodb01.idle_provisioned_table",
        b"1",
        subject,
        b"cur://dynamodb",
        crate::evidence::fact::AmountBasis::Gross { usd_micros: 1 },
        25,
        19,
    )
    .map_err(|error| format!("neighboring-policy finding construction failed: {error}"))?;
    assert_eq!(
        neighboring_finding.rule_id(),
        b"wdynamodb01.idle_provisioned_table"
    );
    let findings = [&premium_finding, &billing_finding, &neighboring_finding];
    let key = premium.binding.resource.clone();
    assert_eq!(key, billing.binding.resource);
    let view = consumer::shared_resource_view_for(&findings, &key)
        .map_err(|error| format!("shared table view construction failed: {error}"))?;
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )
    .map_err(|error| format!("cost-consented report construction failed: {error}"))?;
    let assessment = assess_dynamodb(
        &view,
        &request(
            vec![premium.clone(), billing.clone()],
            DynamoDbRates::unresolved(),
        ),
    );
    assert_eq!(assessment.items().len(), 2);
    assert_eq!(assessment.items()[0].check, CheckId::AutoscalingMinimumPremium);
    assert_eq!(assessment.items()[1].check, CheckId::ProvisionedVsOnDemand);
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(assessment.priced_total_monthly_savings(), 50);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let premium_projection = consumer::assess_and_project_savings_csv(
        &view,
        &safe,
        &request(vec![premium], DynamoDbRates::unresolved()),
        "USD",
        BillingPeriod::Monthly,
    );
    let premium_error = match premium_projection {
        Err(error) => error,
        Ok(_) => return Err("premium without an authoritative rate produced a CSV".to_string()),
    };
    assert!(premium_error.to_string().contains("MissingRate"));
    let (_, rows) = consumer::assess_and_project_savings_csv(
        &view,
        &safe,
        &request(vec![billing], DynamoDbRates::unresolved()),
        "USD",
        BillingPeriod::Monthly,
    )
    .map_err(|error| format!("same-table billing projection failed: {error}"))?;
    let recommendations = current_recommendations(&view, &assessment);
    assert_eq!(recommendations.len(), 2);
    let premium_recommendation = recommendations
        .iter()
        .find(|recommendation| recommendation.check == CheckId::AutoscalingMinimumPremium)
        .ok_or_else(|| "missing explicit unpriced premium recommendation".to_string())?;
    assert_eq!(premium_recommendation.subject_id(), subject);
    assert_eq!(
        premium_recommendation.evidence_reference(),
        EvidenceReference::from_bytes([23; 32])
    );
    assert!(priced_amount_text(premium_recommendation).is_none());
    let billing_recommendation = recommendations
        .iter()
        .find(|recommendation| recommendation.check == CheckId::ProvisionedVsOnDemand)
        .ok_or_else(|| "missing priced billing recommendation".to_string())?;
    assert_eq!(billing_recommendation.subject_id(), subject);
    assert_eq!(
        billing_recommendation.evidence_reference(),
        EvidenceReference::from_bytes([24; 32])
    );
    assert!(rows.contains("123456789012,0.000050,USD,monthly,known\r\n"));
    assert_eq!(rows.lines().count(), 2);
    Ok(())
}

#[test]
fn missing_scope_never_publishes_and_only_billing_recovers()
-> Result<(), String> {
    for (check, valid, expected_classification, amount) in [
        (
            CheckId::AutoscalingMinimumPremium,
            premium_input("tbl-0abc1234", 2),
            Classification::NotAssessed(NotAssessedReason::MissingRate),
            None,
        ),
        (
            CheckId::ProvisionedVsOnDemand,
            billing_input("tbl-0abc1234", 50),
            Classification::Priced { monthly_savings: 50 },
            Some("0.000050"),
        ),
    ] {
        let valid_assessment =
            assess_authoritative(&request(vec![valid.clone()], DynamoDbRates::unresolved()));
        assert_eq!(valid_assessment.items()[0].check, check);
        assert_eq!(
            valid_assessment.items()[0].classification,
            expected_classification
        );
        let projected = consumer::project(valid.clone(), None, true);
        match (expected_classification, amount) {
            (Classification::Priced { .. }, Some(amount)) => {
                let expected_csv =
                    format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n");
                assert_eq!(
                    projected.map_err(|error| {
                        format!("valid scoped evidence should publish: {error}")
                    })?,
                    expected_csv
                );
            }
            (Classification::NotAssessed(NotAssessedReason::MissingRate), None) => {
                let error = match projected {
                    Err(error) => error,
                    Ok(_) => return Err("unresolved premium rate produced a CSV".to_string()),
                };
                assert!(error.contains("MissingRate"));
            }
            _ => return Err("unexpected expected assessment for recovery case".to_string()),
        }

        let mut scope_lost = valid.clone();
        scope_lost.evidence.scope_observed = false;
        let assessment = assess_authoritative(&request(
            vec![scope_lost.clone()],
            DynamoDbRates::unresolved(),
        ));
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(assessment.items()[0].check, check);
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        let scope_error = match consumer::project(scope_lost, None, true) {
            Err(error) => error,
            Ok(_) => return Err("scope loss published stale savings".to_string()),
        };
        assert!(scope_error.contains("MissingDependencyScope"));

        let recovered = consumer::project(valid, None, true);
        match (expected_classification, amount) {
            (Classification::NotAssessed(NotAssessedReason::MissingRate), None) => {
                let error = match recovered {
                    Err(error) => error,
                    Ok(_) => return Err("premium recovered without an authoritative rate".to_string()),
                };
                assert!(error.contains("MissingRate"));
            }
            (Classification::Priced { .. }, Some(amount)) => {
                let expected_csv =
                    format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n");
                assert_eq!(
                    recovered.map_err(|error| {
                        format!("billing evidence did not recover: {error}")
                    })?,
                    expected_csv
                );
            }
            _ => return Err("unexpected expected assessment during recovery".to_string()),
        }
    }
    Ok(())
}

#[test]
fn adverse_evidence_stays_unpublished_without_claiming_premium_recovery() -> Result<(), String> {
    let premium_valid = premium_input("tbl-0abc1234", 2);
    let mut premium_adverse = premium_valid.clone();
    premium_adverse.evidence.interval_observed = false;
    let mut premium_active = premium_valid.clone();
    premium_active.evidence.read_demand_floor = 2;
    premium_active.evidence.write_demand_floor = 2;

    let billing_valid = billing_input("tbl-0abc1234", 50);
    let mut billing_adverse = billing_valid.clone();
    billing_adverse.evidence.costs_observed = false;
    let mut billing_active = billing_valid.clone();
    billing_active.evidence.on_demand_rate_micros_per_request = 101;

    let cases = [
        (
            CheckId::AutoscalingMinimumPremium,
            premium_valid,
            premium_adverse,
            premium_active,
            NotAssessedReason::MissingObservationInterval,
            None,
        ),
        (
            CheckId::ProvisionedVsOnDemand,
            billing_valid,
            billing_adverse,
            billing_active,
            NotAssessedReason::MissingCosts,
            Some("0.000050"),
        ),
    ];

    for (check, valid, adverse, active, reason, amount) in cases {
        let valid_csv = consumer::project(valid.clone(), None, true);
        match (check, amount) {
            (CheckId::AutoscalingMinimumPremium, None) => {
                let error = match valid_csv {
                    Err(error) => error,
                    Ok(_) => return Err("unresolved premium rate produced a CSV".to_string()),
                };
                assert!(error.contains("MissingRate"));
            }
            (CheckId::ProvisionedVsOnDemand, Some(amount)) => {
                let expected_csv =
                    format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n");
                assert_eq!(
                    valid_csv.map_err(|error| {
                        format!("valid billing example should project: {error}")
                    })?,
                    expected_csv
                );
            }
            _ => return Err("unexpected expected assessment for recovery case".to_string()),
        }

        // The rejected case immediately follows the valid case for the same
        // subject. It remains explicitly unknown and publishes no savings.
        let adverse_assessment =
            assess_authoritative(&request(vec![adverse.clone()], DynamoDbRates::unresolved()));
        assert_eq!(adverse_assessment.items().len(), 1);
        assert_eq!(adverse_assessment.items()[0].check, check);
        assert_eq!(
            adverse_assessment.items()[0].classification,
            Classification::NotAssessed(reason)
        );
        assert!(adverse_assessment.publication().is_empty());
        assert_eq!(adverse_assessment.priced_total_monthly_savings(), 0);
        let adverse_error = match consumer::project(adverse, None, true) {
            Err(error) => error,
            Ok(_) => return Err("unpriced adverse evidence produced a CSV row".to_string()),
        };
        assert!(adverse_error.contains("NotPriced"));
        assert!(adverse_error.contains(&format!("{reason:?}")));

        let recovered_csv = consumer::project(valid, None, true);
        match (check, amount) {
            (CheckId::AutoscalingMinimumPremium, None) => {
                let error = match recovered_csv {
                    Err(error) => error,
                    Ok(_) => return Err("premium recovered without an authoritative rate".to_string()),
                };
                assert!(error.contains("MissingRate"));
            }
            (CheckId::ProvisionedVsOnDemand, Some(amount)) => {
                let expected_csv =
                    format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n");
                assert_eq!(
                    recovered_csv.map_err(|error| {
                        format!("billing evidence failed to recover: {error}")
                    })?,
                    expected_csv
                );
            }
            _ => return Err("unexpected expected assessment during recovery".to_string()),
        }

        // An active billing counterexample has no matching recommendation;
        // an active premium candidate still has no price without a resolver.
        let active_assessment =
            assess_authoritative(&request(vec![active.clone()], DynamoDbRates::unresolved()));
        assert_eq!(
            active_assessment.items()[0].classification,
            if check == CheckId::AutoscalingMinimumPremium {
                Classification::NotAssessed(NotAssessedReason::MissingRate)
            } else {
                Classification::NotEligible
            }
        );
        assert!(active_assessment.publication().is_empty());
        assert_eq!(active_assessment.priced_total_monthly_savings(), 0);
        let active_error = consumer::project(active, None, true);
        match (check, active_error) {
            (CheckId::AutoscalingMinimumPremium, Err(error)) => {
                assert!(error.contains("MissingRate"));
            }
            (CheckId::ProvisionedVsOnDemand, Err(error)) => {
                assert!(error.contains("got 0"));
            }
            (_, Ok(_)) => return Err("active counterexample produced a CSV row".to_string()),
            _ => return Err("unexpected active counterexample result".to_string()),
        }
    }
    Ok(())
}

#[test]
fn non_dynamodb_kind_is_unknown_and_never_published() -> Result<(), String> {
    for mut input in [
        premium_input("tbl-0abc1234", 2),
        billing_input("tbl-0abc1234", 50),
    ] {
        input.binding.resource.kind = Kind::parse("AWS::EC2::Instance")
            .map_err(|error| format!("counterexample kind is invalid: {error}"))?;
        let assessment =
            assess_authoritative(&request(vec![input.clone()], DynamoDbRates::resolved(1)));
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        let error = match consumer::project(input, Some(1), true) {
            Err(error) => error,
            Ok(_) => return Err("wrong resource kind produced a recommendation".to_string()),
        };
        assert!(error.contains("got 0"));
    }
    Ok(())
}
