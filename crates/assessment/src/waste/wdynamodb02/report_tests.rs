#[test]
fn current_deployed_finding_reaches_savings_csv_consumer_and_stale_recovery_is_denied() {
    let cases = [
        (
            CheckId::ExcessReadUnits,
            "tbl-current-read-csv",
            read_ev(100, 0, 744, 744),
            "wdynamodb02.excess_read_units",
        ),
        (
            CheckId::ExcessWriteUnits,
            "tbl-current-write-csv",
            write_ev(100, 0, 744, 744),
            "wdynamodb02.excess_write_units",
        ),
    ];
    for (check, subject, evidence, stable_id) in cases {
        let deployed = input(check, subject, evidence);
        let inputs = [deployed.clone()];
        let findings = view_findings(&inputs);
        let keys = view_keys(&inputs);
        let finding_refs: Vec<_> = findings.iter().collect();
        let view = view_for(&finding_refs, &keys).expect("valid current view");
        let assessment = assess_dynamodb(
            &view,
            &request(vec![deployed.clone()], DynamoDbRates::resolved(1)),
        );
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
                monthly_savings: 73_000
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
        assert_eq!(recs[0].priced_monthly_savings_micros(), Some(73_000));
        assert!(
            savings_input(
                &view,
                &assessment,
                &recs[0],
                Some("0.073000"),
                "USD",
                BillingPeriod::Monthly,
            )
            .expect("current priced finding reaches the real savings CSV input")
            .is_some()
        );
        let mut csv_inputs = Vec::new();
        for recommendation in &recs {
            let amount = priced_amount_text(recommendation);
            csv_inputs.push(
                savings_input(
                    &view,
                    &assessment,
                    recommendation,
                    amount.as_deref(),
                    "USD",
                    BillingPeriod::Monthly,
                )
                .expect("authenticated current finding reaches CSV input")
                .expect("priced result becomes a savings row"),
            );
        }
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
                "{}123456789012,0.073000,USD,monthly,known\r\n",
                crate::report::csv::savings::SAVINGS_CSV_HEADER,
            )
        );

        let mut stale_input = deployed.clone();
        stale_input.binding.period += 1;
        let stale = assess_dynamodb(
            &view,
            &request(vec![stale_input], DynamoDbRates::resolved(1)),
        );
        assert_eq!(
            stale.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );
        assert!(current_recommendations(&view, &stale).is_empty());
        assert!(stale.publication().is_empty());
        assert_eq!(stale.priced_total_monthly_savings(), 0);

        let recovered =
            assess_dynamodb(&view, &request(vec![deployed], DynamoDbRates::resolved(1)));
        assert_eq!(recovered, assessment);
        let recovered_recs = current_recommendations(&view, &recovered);
        assert_eq!(recovered_recs, recs);
        let recovered_csv_inputs: Vec<_> = recovered_recs
            .iter()
            .map(|recommendation| {
                let amount = priced_amount_text(recommendation);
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
