#[test]
fn foreign_kind_is_rejected_then_valid_table_recovers_for_both_ids() {
    for (check, subject, evidence) in [
        (
            CheckId::ExcessReadUnits,
            "tbl-kind-read",
            read_ev(10, 0, 1, 1),
        ),
        (
            CheckId::ExcessWriteUnits,
            "tbl-kind-write",
            write_ev(10, 0, 1, 1),
        ),
    ] {
        let valid = input(check, subject, evidence);
        let mut foreign = valid.clone();
        foreign.binding.resource.kind = Kind::parse("AWS::S3::Bucket").expect("valid S3 kind");
        let unbound = classify_batch(
            None,
            std::slice::from_ref(&foreign),
            DynamoDbRates::resolved(1),
            10,
        );
        assert_eq!(
            unbound[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );

        let foreign_inputs = [foreign.clone()];
        let foreign_findings = view_findings(&foreign_inputs);
        let foreign_keys = view_keys(&foreign_inputs);
        let foreign_refs: Vec<_> = foreign_findings.iter().collect();
        let foreign_view = view_for(&foreign_refs, &foreign_keys).expect("foreign view");
        let rejected = assess_dynamodb(
            &foreign_view,
            &request(vec![foreign], DynamoDbRates::resolved(1)),
        );
        assert_eq!(
            rejected.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );
        assert!(rejected.publication().is_empty());
        assert_eq!(rejected.priced_total_monthly_savings(), 0);
        assert!(current_recommendations(&foreign_view, &rejected).is_empty());

        let valid_inputs = [valid.clone()];
        let valid_findings = view_findings(&valid_inputs);
        let valid_keys = view_keys(&valid_inputs);
        let valid_refs: Vec<_> = valid_findings.iter().collect();
        let valid_view = view_for(&valid_refs, &valid_keys).expect("DynamoDB view");
        let recovered = assess_dynamodb(
            &valid_view,
            &request(vec![valid], DynamoDbRates::resolved(1)),
        );
        assert_eq!(recovered.publication().len(), 1);
        assert_eq!(recovered.priced_total_monthly_savings(), 7_300);
        let recommendations = current_recommendations(&valid_view, &recovered);
        assert_eq!(recommendations.len(), 1);
        assert_eq!(recommendations[0].check, check);
        assert!(
            savings_input(
                &valid_view,
                &recovered,
                &recommendations[0],
                &SavingsTerms {
                    amount: Some("0.007300"),
                    currency: "USD",
                    billing_period: BillingPeriod::Monthly,
                },
            )
            .expect("valid DynamoDB recovery reaches savings CSV input")
            .is_some()
        );
    }
}
