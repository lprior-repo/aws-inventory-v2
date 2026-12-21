#[test]
fn batch_report_prices_distinct_dimension_rates_and_retention_blocks_only_affected_item() {
    let inputs = [
        input(
            CheckId::ExcessReadUnits,
            "tbl-batch-read-protection",
            read_ev(100, 0, 744, 744),
        ),
        input(
            CheckId::ExcessWriteUnits,
            "tbl-batch-write-protection",
            write_ev(100, 0, 744, 744),
        ),
    ];
    let findings = view_findings(&inputs);
    let keys = view_keys(&inputs);
    let refs: Vec<_> = findings.iter().collect();
    let view = view_for(&refs, &keys).expect("valid deployed batch view");
    let rates = DynamoDbRates::resolved_dimensions(2, 3);
    let mut adverse = inputs.to_vec();
    adverse[0].deletion_protected = true;
    let report = assess_dynamodb(&view, &request(adverse, rates));
    assert_eq!(report.items().len(), 2);
    assert_eq!(report.publication().len(), 1);
    assert_eq!(
        report.items()[0].classification,
        Classification::NotEligible
    );
    assert_eq!(
        report.items()[1].classification,
        Classification::Priced {
            monthly_savings: 219_000
        }
    );
    let recs = current_recommendations(&view, &report);
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].check, CheckId::ExcessWriteUnits);
    assert_eq!(recs[0].priced_monthly_savings_micros(), Some(219_000));
    assert_eq!(report.priced_total_monthly_savings(), 219_000);
}

#[test]
fn batch_report_prices_read_and_write_with_distinct_dimension_rates() {
    let inputs = [
        input(
            CheckId::ExcessReadUnits,
            "tbl-batch-read-csv",
            read_ev(100, 0, 744, 744),
        ),
        input(
            CheckId::ExcessWriteUnits,
            "tbl-batch-write-csv",
            write_ev(100, 0, 744, 744),
        ),
    ];
    let findings = view_findings(&inputs);
    let keys = view_keys(&inputs);
    let refs: Vec<_> = findings.iter().collect();
    let view = view_for(&refs, &keys).expect("valid deployed batch view");
    let assessment = assess_dynamodb(
        &view,
        &request(inputs.to_vec(), DynamoDbRates::resolved_dimensions(2, 3)),
    );
    assert_eq!(assessment.items().len(), 2);
    assert_eq!(assessment.publication().len(), 2);
    assert_eq!(assessment.priced_total_monthly_savings(), 365_000);
    let recommendations = current_recommendations(&view, &assessment);
    assert_eq!(recommendations.len(), 2);
    assert!(recommendations.iter().any(|item| {
        item.check == CheckId::ExcessReadUnits
            && item.priced_monthly_savings_micros() == Some(146_000)
    }));
    assert!(recommendations.iter().any(|item| {
        item.check == CheckId::ExcessWriteUnits
            && item.priced_monthly_savings_micros() == Some(219_000)
    }));
    let amounts: Vec<_> = recommendations.iter().map(priced_amount_text).collect();
    let csv_inputs: Vec<_> = recommendations
        .iter()
        .zip(&amounts)
        .map(|(recommendation, amount)| {
            savings_input(
                &view,
                &assessment,
                recommendation,
                amount.as_deref(),
                "USD",
                BillingPeriod::Monthly,
            )
            .expect("batch recommendations reach the public savings input")
            .expect("priced batch row is published")
        })
        .collect();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = crate::report::redaction::RedactionPolicy::new(&accounts, &resources, &contacts)
        .with_cost_consent();
    let report = crate::report::redaction::share_view(&view, &policy)
        .expect("deployed batch can be shared with cost consent");
    let csv = crate::report::csv::savings::encode_savings_csv(&view, &report, &csv_inputs)
        .expect("batch reaches the public CSV report consumer");
    assert!(csv.contains("123456789012,0.146000,USD,monthly,known\r\n"));
    assert!(csv.contains("123456789012,0.219000,USD,monthly,known\r\n"));
    assert_eq!(csv.lines().count(), 3);
}

#[test]
fn current_deployed_finding_reaches_savings_csv_consumer_and_stale_recovery_is_denied() {
    let cases = [
        (
            CheckId::ExcessReadUnits,
            "tbl-current-read-csv",
            read_ev(100, 0, 744, 744),
            DynamoDbRates::resolved_dimensions(2, 3),
            146_000,
            "0.146000",
            "wdynamodb02.excess_read_units",
        ),
        (
            CheckId::ExcessWriteUnits,
            "tbl-current-write-csv",
            write_ev(100, 0, 744, 744),
            DynamoDbRates::resolved_dimensions(2, 3),
            219_000,
            "0.219000",
            "wdynamodb02.excess_write_units",
        ),
    ];
    for (check, subject, evidence, rates, expected_savings, expected_amount, stable_id) in cases {
        let deployed = input(check, subject, evidence);
        let inputs = [deployed.clone()];
        let findings = view_findings(&inputs);
        let keys = view_keys(&inputs);
        let finding_refs: Vec<_> = findings.iter().collect();
        let view = view_for(&finding_refs, &keys).expect("valid current view");
        let assessment = assess_dynamodb(&view, &request(vec![deployed.clone()], rates));
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(assessment.publication().len(), 1);
        assert_eq!(assessment.items()[0].check, check);
        assert_eq!(
            assessment.items()[0].binding.evidence_reference,
            deployed.binding.evidence_reference
        );
        assert_eq!(
            assessment.items()[0].binding.period,
            deployed.binding.period
        );
        assert_eq!(
            assessment.items()[0].classification,
            Classification::Priced {
                monthly_savings: expected_savings,
            }
        );
        let recs = current_recommendations(&view, &assessment);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].check, check);
        assert_eq!(recs[0].finding.finding().rule_id(), stable_id.as_bytes());
        assert_eq!(
            recs[0]
                .finding
                .finding()
                .selected_provenance()
                .evidence_reference(),
            deployed.binding.evidence_reference
        );
        assert_eq!(
            recs[0].priced_monthly_savings_micros(),
            Some(expected_savings)
        );
        assert!(
            savings_input(
                &view,
                &assessment,
                &recs[0],
                Some(expected_amount),
                "USD",
                BillingPeriod::Monthly,
            )
            .expect("current priced finding reaches the real savings CSV input")
            .is_some()
        );
        assert_eq!(
            savings_input(
                &view,
                &assessment,
                &recs[0],
                Some(expected_amount),
                "EUR",
                BillingPeriod::Annual,
            ),
            Err(crate::report::csv::savings::SavingsInputError::InvalidCurrency)
        );
        assert_eq!(
            savings_input(
                &view,
                &assessment,
                &recs[0],
                Some(expected_amount),
                "USD",
                BillingPeriod::Annual,
            ),
            Err(crate::report::csv::savings::SavingsInputError::InvalidAmount)
        );
        let amounts: Vec<_> = recs.iter().map(priced_amount_text).collect();
        let csv_inputs: Vec<_> = recs
            .iter()
            .zip(&amounts)
            .map(|(recommendation, amount)| {
                savings_input(
                    &view,
                    &assessment,
                    recommendation,
                    amount.as_deref(),
                    "USD",
                    BillingPeriod::Monthly,
                )
                .expect("authenticated current finding reaches CSV input")
                .expect("priced result becomes a savings row")
            })
            .collect();
        let accounts: [AccountId; 0] = [];
        let resources: [ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let report_policy =
            crate::report::redaction::RedactionPolicy::new(&accounts, &resources, &contacts)
                .with_cost_consent();
        let safe_report = crate::report::redaction::share_view(&view, &report_policy)
            .expect("current assessment creates a share-safe report");
        let csv = crate::report::csv::savings::encode_savings_csv(&view, &safe_report, &csv_inputs)
            .expect("read and write policies reach the public CSV encoder");
        assert_eq!(
            csv,
            format!(
                "{}123456789012,{expected_amount},USD,monthly,known\r\n",
                crate::report::csv::savings::SAVINGS_CSV_HEADER,
            )
        );

        let mut stale_input = deployed.clone();
        stale_input.binding.period += 1;
        let stale = assess_dynamodb(&view, &request(vec![stale_input], rates));
        assert_eq!(
            stale.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );
        assert!(current_recommendations(&view, &stale).is_empty());
        assert!(stale.publication().is_empty());
        assert_eq!(stale.priced_total_monthly_savings(), 0);

        let recovered = assess_dynamodb(&view, &request(vec![deployed], rates));
        assert_eq!(recovered, assessment);
        let recovered_recs = current_recommendations(&view, &recovered);
        assert_eq!(recovered_recs, recs);
        let recovered_amounts: Vec<_> = recovered_recs.iter().map(priced_amount_text).collect();
        let recovered_csv_inputs: Vec<_> = recovered_recs
            .iter()
            .zip(&recovered_amounts)
            .map(|(recommendation, amount)| {
                savings_input(
                    &view,
                    &recovered,
                    recommendation,
                    amount.as_deref(),
                    "USD",
                    BillingPeriod::Monthly,
                )
                .expect("recovered current finding reaches CSV input")
                .expect("recovered priced result becomes a savings row")
            })
            .collect();
        let recovered_csv = crate::report::csv::savings::encode_savings_csv(
            &view,
            &safe_report,
            &recovered_csv_inputs,
        )
        .expect("recovered read/write finding reaches the public CSV encoder");
        assert_eq!(recovered_csv, csv);
    }
}

#[test]
fn assessment_rejects_digest_mismatch_with_current_finding() {
    let check = CheckId::ExcessReadUnits;
    let deployed = input(check, "tbl-digest-boundary", read_ev(100, 0, 744, 744));
    let view_inputs = [deployed.clone()];
    let findings = view_findings(&view_inputs);
    let keys = view_keys(&view_inputs);
    let refs: Vec<_> = findings.iter().collect();
    let view = view_for(&refs, &keys).expect("current deployed view");
    let rates = DynamoDbRates::resolved(1);
    let mut mismatched = deployed.clone();
    mismatched.evidence.deployed_resource_digest = Some([0xA5; 32]);

    let rejected = assess_dynamodb(&view, &request(vec![mismatched], rates));
    assert_eq!(
        rejected.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    assert!(rejected.publication().is_empty());
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    let rejected_recommendations = current_recommendations(&view, &rejected);
    assert_eq!(rejected_recommendations.len(), 1);
    assert_eq!(
        rejected_recommendations[0].outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::InvalidBinding,
        }
    );

    let recovered = assess_dynamodb(&view, &request(vec![deployed], rates));
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(recovered.priced_total_monthly_savings(), 73_000);
}
