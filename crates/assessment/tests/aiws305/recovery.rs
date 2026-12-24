use super::*;

#[test]
fn invalid_interval_tombstones_previous_price() -> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "attestation",
    )?;
    let mut log = FindingLog::new();
    let mut builder = BucketSections::new();
    let (classification, amount) = publish_and_project(
        &mut log,
        &mut builder,
        CheckId::SmallObjectTransitionOverhead,
        transition(Some(100), Some(45)),
        &resource,
        "ws305.attestation",
        1,
    )?;
    assert_eq!(
        classification,
        Classification::Priced { monthly_cents: 995 }
    );
    assert_eq!(amount, "9.95");
    assert_eq!(log.entries().len(), 1);
    let retained = format!(
        "{:?}",
        log.entries().first().ok_or("initial finding missing")?
    );

    let result = classify_and_record_bucket(
        &mut log,
        &mut builder,
        CheckId::SmallObjectTransitionOverhead,
        transition(Some(100), Some(45)),
        None,
        None,
        &resource,
        0,
        1_700_000_000_000,
        "ws305.attestation",
    );
    assert!(matches!(
        result,
        Err(BucketIntakeError::InvalidObservationWindow)
    ));
    let view = builder.view(&log)?;
    let unavailable = view
        .section("ws305.attestation")
        .ok_or("unavailable section missing")?;
    assert_eq!(
        unavailable.status(),
        inventory_assessment::evidence::status::SectionStatus::Unavailable
    );
    assert!(unavailable.findings().is_empty());
    assert_eq!(builder.view(&log)?.finish().sections().len(), 1);
    assert_eq!(log.entries().len(), 1);
    let current_entry = log.entries().first().ok_or("retained finding missing")?;
    assert_eq!(format!("{current_entry:?}"), retained);
    let mut stale_amount = String::new();
    assert!(
        current_savings_recommendation(
            &view,
            &BucketFindingIdentity {
                rule_id: TRANSITION_RULE_ID,
                rule_version: RULE_VERSION,
                resource: &resource,
                period: 1,
            },
            "ws305.attestation",
            &mut stale_amount,
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    assert!(stale_amount.is_empty());
    let view = view.finish();
    let accounts: [inventory_core::inventory::AccountId; 0] = [];
    let resources: [inventory_core::inventory::ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = inventory_assessment::report::redaction::RedactionPolicy::new(
        &accounts, &resources, &contacts,
    )
    .with_cost_consent();
    let safe = inventory_assessment::report::redaction::share_view(&view, &policy)?;
    assert_eq!(
        inventory_assessment::report::csv::savings::encode_savings_csv(&view, &safe, &[],)?,
        inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn repeated_boundary_evidence_is_deduplicated() -> Result<(), Box<dyn Error>> {
    let resource = resource_key("123456789012", "us-east-1", "AWS::S3::Bucket", "recovery")?;
    let cases = [
        (
            CheckId::SmallObjectTransitionOverhead,
            transition(Some(100), Some(45)),
            "ws305.recovery.transition",
            Classification::Priced { monthly_cents: 995 },
            "9.95",
        ),
        (
            CheckId::UnusedReplicationDestination,
            replication(Some(50), Some(120)),
            "ws305.recovery.replication",
            Classification::Priced { monthly_cents: 123 },
            "1.23",
        ),
    ];
    let mut log = FindingLog::new();
    let mut builder = BucketSections::new();
    for (check, evidence, section_id, expected, expected_amount) in cases {
        let (first, first_amount) = publish_and_project(
            &mut log,
            &mut builder,
            check,
            evidence,
            &resource,
            section_id,
            1,
        )?;
        assert_eq!(first, expected);
        assert_eq!(first_amount, expected_amount);
    }
    for (check, evidence, section_id, expected, expected_amount) in cases {
        let (replay, replay_amount) = publish_and_project(
            &mut log,
            &mut builder,
            check,
            evidence,
            &resource,
            section_id,
            1,
        )?;
        assert_eq!(replay, expected);
        assert_eq!(replay_amount, expected_amount);
        let view = builder.view(&log)?;
        assert_eq!(
            view.section(section_id)
                .ok_or("section missing")?
                .findings()
                .len(),
            1
        );
    }
    assert_eq!(log.entries().len(), 2);
    assert!(
        log.entries()
            .iter()
            .any(|entry| entry.rule_id() == TRANSITION_RULE_ID)
    );
    assert!(
        log.entries()
            .iter()
            .any(|entry| entry.rule_id() == REPLICATION_RULE_ID)
    );
    Ok(())
}

#[test]
fn adverse_replacement_cannot_reuse_previous_successful_price() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            CheckId::SmallObjectTransitionOverhead,
            transition(Some(100), Some(45)),
            transition(Some(100), Some(29)),
            "ws305.recovery.transition",
            Classification::Priced { monthly_cents: 995 },
            "9.95",
        ),
        (
            CheckId::UnusedReplicationDestination,
            replication(Some(50), Some(120)),
            replication(Some(50), Some(29)),
            "ws305.recovery.replication",
            Classification::Priced { monthly_cents: 123 },
            "1.23",
        ),
    ];
    for (check, valid, active_counterexample, section_id, expected, expected_amount) in cases {
        let resource = resource_key("123456789012", "us-east-1", "AWS::S3::Bucket", "recovery")?;
        let mut log = FindingLog::new();
        let mut builder = BucketSections::new();
        let (priced, amount) = publish_and_project(
            &mut log,
            &mut builder,
            check,
            valid,
            &resource,
            section_id,
            1,
        )?;
        assert_eq!(priced, expected);
        assert_eq!(amount, expected_amount);
        let retained = format!(
            "{:?}",
            log.entries().first().ok_or("initial finding missing")?
        );

        // The counterexample has complete evidence and resolved prices, but its
        // observation interval is inside the lookback, so it must not publish.
        let adverse = publish_and_project(
            &mut log,
            &mut builder,
            check,
            active_counterexample,
            &resource,
            section_id,
            2,
        );
        let error = adverse.err().ok_or("active counterexample was accepted")?;
        assert!(matches!(
            error.downcast_ref::<BucketIntakeError>(),
            Some(BucketIntakeError::UnpricedObservation)
        ));
        let view = builder.view(&log)?;
        let unavailable = view.section(section_id).ok_or("section missing")?;
        assert_eq!(
            unavailable.status(),
            inventory_assessment::evidence::status::SectionStatus::Unavailable
        );
        assert!(unavailable.findings().is_empty());
        assert_eq!(builder.view(&log)?.finish().sections().len(), 1);
        assert_eq!(log.entries().len(), 1);
        let current_entry = log.entries().first().ok_or("retained finding missing")?;
        assert_eq!(format!("{current_entry:?}"), retained);
        let mut stale_amount = String::new();
        assert!(
            current_savings_recommendation(
                &view,
                &BucketFindingIdentity {
                    rule_id: rule_for(check),
                    rule_version: RULE_VERSION,
                    resource: &resource,
                    period: 1,
                },
                section_id,
                &mut stale_amount,
                "USD",
                BillingPeriod::Monthly,
            )
            .is_err()
        );
        assert!(stale_amount.is_empty());

        let (recovered, recovered_amount) = publish_and_project(
            &mut log,
            &mut builder,
            check,
            valid,
            &resource,
            section_id,
            3,
        )?;
        assert_eq!(recovered, expected);
        assert_eq!(recovered_amount, expected_amount);
        let view = builder.view(&log)?;
        let current = view
            .section(section_id)
            .ok_or("recovered section missing")?;
        assert_eq!(
            current.status(),
            inventory_assessment::evidence::status::SectionStatus::Complete
        );
        assert_eq!(current.findings().len(), 1);
        assert_eq!(
            current
                .findings()
                .first()
                .ok_or("recovered finding missing")?
                .finding()
                .rule_id(),
            rule_for(check)
        );
        assert_eq!(log.entries().len(), 2);
        assert!(
            log.entries()
                .iter()
                .all(|entry| entry.rule_id() == rule_for(check))
        );
    }
    Ok(())
}
