use crate::report::csv::savings::{BillingPeriod, SAVINGS_CSV_HEADER};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(30303),
        ..ProptestConfig::default()
    })]

    #[test]
    fn bounded_safe_pricing_matches_independent_consumer_oracle(
        excess_per_side in 1i128..=20,
        premium_rate in 1i128..=100,
        billing_delta in 10i128..=10_000,
    ) {
        // Keep generated values far inside i128 bounds; expected amounts use
        // independent arithmetic for each policy's actual evidence shape.
        let premium_micros = 2 * excess_per_side * 720 * premium_rate;
        let billing_micros = billing_delta;
        for (input, rate, expected_micros) in [
            (
                premium_input("tbl-0abc1234", excess_per_side),
                premium_rate,
                premium_micros,
            ),
            (billing_input("tbl-0abc1234", billing_delta), 1, billing_micros),
        ] {
            let dollars = expected_micros / 1_000_000;
            let fractional = expected_micros % 1_000_000;
            let expected = format!(
                "{SAVINGS_CSV_HEADER}123456789012,{dollars}.{fractional:06},USD,monthly,known\r\n"
            );
            prop_assert_eq!(consumer::project(input, Some(rate), true), Ok(expected));
        }
    }
}

#[test]
fn priced_billing_projects_a_known_savings_row() {
    let csv = consumer::project(billing_input("tbl-0abc1234", 50), Some(1), true)
        .expect("priced billing subject projects");
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.000050,USD,monthly,known\r\n")
    );
}

#[test]
fn monthly_only_projection_rejects_annual_labeling() {
    let result = consumer::project_with_billing_period(
        billing_input("tbl-0abc1234", 50),
        Some(1),
        true,
        "USD",
        BillingPeriod::Annual,
    );
    assert!(
        result
            .expect_err("monthly savings must not be labeled annually")
            .contains("DynamoDB savings are monthly")
    );
}

#[test]
fn deployed_same_table_dual_ids_project_independently() {
    let subject = "tbl-0abc1234";
    let premium = premium_input(subject, 2);
    let billing = billing_input(subject, 50);
    let premium_finding = consumer::dynamo_finding_for_input(&premium).expect("premium finding");
    let billing_finding = consumer::dynamo_finding_for_input(&billing).expect("billing finding");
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
    .expect("neighboring-policy fixture finding");
    assert_eq!(
        neighboring_finding.rule_id(),
        b"wdynamodb01.idle_provisioned_table"
    );
    let findings = [&premium_finding, &billing_finding, &neighboring_finding];
    let key = premium.binding.resource.clone();
    assert_eq!(key, billing.binding.resource);
    let view = consumer::shared_resource_view_for(&findings, &key).expect("shared table view");
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )
    .expect("cost-consented report");
    let assessment = assess_dynamodb(
        &view,
        &request(vec![premium, billing], DynamoDbRates::resolved(1)),
    );
    let rows = project_savings_csv(&view, &safe, &assessment, "USD", BillingPeriod::Monthly)
        .expect("both same-table recommendations project");
    assert_eq!(assessment.items().len(), 2);
    assert_eq!(assessment.publication().len(), 2);
    assert_eq!(assessment.priced_total_monthly_savings(), 2930);
    let recommendations = current_recommendations(&view, &assessment);
    assert_eq!(recommendations.len(), 2);
    for (check, reference) in [
        (
            CheckId::AutoscalingMinimumPremium,
            EvidenceReference::from_bytes([23; 32]),
        ),
        (
            CheckId::ProvisionedVsOnDemand,
            EvidenceReference::from_bytes([24; 32]),
        ),
    ] {
        let recommendation = recommendations
            .iter()
            .find(|recommendation| recommendation.check == check)
            .expect("both check IDs have current recommendations");
        assert_eq!(recommendation.subject_id(), subject);
        assert_eq!(recommendation.evidence_reference(), reference);
    }
    assert!(rows.contains("123456789012,0.002880,USD,monthly,known\r\n"));
    assert!(rows.contains("123456789012,0.000050,USD,monthly,known\r\n"));
    assert_eq!(rows.lines().count(), 3);
}

#[test]
fn missing_dependency_scope_rejects_after_success_and_recovers_at_consumer_boundary() {
    for (check, valid, amount) in [
        (
            CheckId::AutoscalingMinimumPremium,
            premium_input("tbl-0abc1234", 2),
            "0.002880",
        ),
        (
            CheckId::ProvisionedVsOnDemand,
            billing_input("tbl-0abc1234", 50),
            "0.000050",
        ),
    ] {
        let expected_csv =
            format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n");
        assert_eq!(
            consumer::project(valid.clone(), Some(1), true)
                .expect("valid scoped evidence publishes through the consumer"),
            expected_csv
        );

        let mut scope_lost = valid.clone();
        scope_lost.evidence.scope_observed = false;
        let assessment = assess_authoritative(&request(
            vec![scope_lost.clone()],
            DynamoDbRates::resolved(1),
        ));
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(assessment.items()[0].check, check);
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        assert!(
            consumer::project(scope_lost, Some(1), true)
                .expect_err("scope loss cannot publish stale savings")
                .contains("MissingDependencyScope")
        );

        assert_eq!(
            consumer::project(valid, Some(1), true)
                .expect("same-subject evidence recovers after scope is restored"),
            expected_csv
        );
    }
}

#[test]
fn valid_adverse_recovery_is_id_scoped_and_never_stale() {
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
            "0.002880",
        ),
        (
            CheckId::ProvisionedVsOnDemand,
            billing_valid,
            billing_adverse,
            billing_active,
            NotAssessedReason::MissingCosts,
            "0.000050",
        ),
    ];

    for (check, valid, adverse, active, reason, amount) in cases {
        let expected_csv =
            format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n");
        let valid_csv = consumer::project(valid.clone(), Some(1), true)
            .expect("valid deployed example projects");
        assert_eq!(valid_csv, expected_csv);

        // The rejected case immediately follows the valid case for the same
        // subject. It remains explicitly unknown and publishes no savings.
        let adverse_assessment =
            assess_authoritative(&request(vec![adverse.clone()], DynamoDbRates::resolved(1)));
        assert_eq!(adverse_assessment.items().len(), 1);
        assert_eq!(adverse_assessment.items()[0].check, check);
        assert_eq!(
            adverse_assessment.items()[0].classification,
            Classification::NotAssessed(reason)
        );
        assert!(adverse_assessment.publication().is_empty());
        assert_eq!(adverse_assessment.priced_total_monthly_savings(), 0);
        let adverse_error = consumer::project(adverse, Some(1), true)
            .expect_err("unpriced adverse evidence cannot produce a CSV row");
        assert!(adverse_error.contains("NotPriced"));
        assert!(adverse_error.contains(&format!("{reason:?}")));

        let recovered_csv = consumer::project(valid, Some(1), true)
            .expect("valid evidence recovers after rejection");
        assert_eq!(recovered_csv, expected_csv);

        // An active counterexample has no matching recommendation at all.
        let active_assessment =
            assess_authoritative(&request(vec![active.clone()], DynamoDbRates::resolved(1)));
        assert_eq!(
            active_assessment.items()[0].classification,
            Classification::NotEligible
        );
        assert!(active_assessment.publication().is_empty());
        assert_eq!(active_assessment.priced_total_monthly_savings(), 0);
        let active_error = consumer::project(active, Some(1), true)
            .expect_err("active counterexample cannot produce a CSV row");
        assert!(active_error.contains("got 0"));
    }
}

#[test]
fn non_dynamodb_kind_is_unknown_and_never_published() {
    for mut input in [
        premium_input("tbl-0abc1234", 2),
        billing_input("tbl-0abc1234", 50),
    ] {
        input.binding.resource.kind =
            Kind::parse("AWS::EC2::Instance").expect("valid counterexample kind");
        let assessment =
            assess_authoritative(&request(vec![input.clone()], DynamoDbRates::resolved(1)));
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        let error = consumer::project(input, Some(1), true)
            .expect_err("wrong kind cannot produce a recommendation");
        assert!(error.contains("got 0"));
    }
}
