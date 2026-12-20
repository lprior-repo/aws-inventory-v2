use crate::report::csv::savings::SAVINGS_CSV_HEADER;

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
        let expected_csv = format!(
            "{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n"
        );
        let valid_csv = consumer::project(valid.clone(), Some(1), true)
            .expect("valid deployed example projects");
        assert_eq!(valid_csv, expected_csv);

        // The rejected case immediately follows the valid case for the same
        // subject. It remains explicitly unknown and publishes no savings.
        let adverse_assessment = assess_authoritative(&request(
            vec![adverse.clone()],
            DynamoDbRates::resolved(1),
        ));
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
        let active_assessment = assess_authoritative(&request(
            vec![active.clone()],
            DynamoDbRates::resolved(1),
        ));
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
        let assessment = assess_authoritative(&request(
            vec![input.clone()],
            DynamoDbRates::resolved(1),
        ));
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
