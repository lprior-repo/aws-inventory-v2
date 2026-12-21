use super::*;

fn publish(
    check: CheckId,
    evidence: &Ec2Evidence<'_>,
    key: &ResourceKey,
    source: &[u8],
) -> Result<(Classification, String), Box<dyn Error>> {
    publish_batch(check, std::slice::from_ref(evidence), key, source)
}

fn publish_batch(
    check: CheckId,
    evidence: &[Ec2Evidence<'_>],
    key: &ResourceKey,
    source: &[u8],
) -> Result<(Classification, String), Box<dyn Error>> {
    let outcomes = wec203::assess_many(evidence)?;
    let outcome = outcomes
        .iter()
        .find(|outcome| outcome.check_id == check)
        .expect("assess_all returns every registered check");
    let finding = finding(
        source,
        outcome.subject_key.as_bytes(),
        outcome.evidence_period,
    )?;
    let (view, bound) = view_of(&finding, key, source)?;
    let safe = safe_report_of(&view)?;
    let projection =
        wec203::recommendation_projection(outcome, bound, "USD", Wec203BillingPeriod::Monthly)?;
    let csv = wec203::encode_savings_projection(&view, &safe, &projection)?;
    Ok((outcome.classification, csv))
}

fn assert_valid_adverse_counterexample_and_recovery(
    check: CheckId,
    valid: &Ec2Evidence<'_>,
    rejected: &Ec2Evidence<'_>,
    counterexample: &Ec2Evidence<'_>,
    key: &ResourceKey,
    source: &[u8],
    expected_amount: &str,
) -> Result<(), Box<dyn Error>> {
    let (accepted, accepted_csv) = publish(check, valid, key, source)?;
    assert!(matches!(accepted, Classification::Priced { .. }));
    let accepted_suffix = format!("123456789012,{expected_amount},USD,monthly,known\r\n");
    assert!(accepted_csv.ends_with(accepted_suffix.as_str()));

    let (rejected, rejected_csv) = publish(check, rejected, key, source)?;
    assert_eq!(
        rejected,
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    );
    assert!(
        rejected_csv.ends_with("123456789012,,USD,monthly,unknown\r\n"),
        "rejected input retained a prior amount: {rejected_csv}",
    );

    let (counterexample, counterexample_csv) = publish(check, counterexample, key, source)?;
    assert_eq!(counterexample, Classification::NotEligible);
    assert!(
        counterexample_csv.ends_with("123456789012,,USD,monthly,unknown\r\n"),
        "active counterexample produced a match: {counterexample_csv}",
    );

    let (recovered, recovered_csv) = publish(check, valid, key, source)?;
    assert_eq!(recovered, accepted);
    assert_eq!(recovered_csv, accepted_csv);
    Ok(())
}

#[test]
fn legacy_post_rejection_recovery_through_consumer() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let valid = full_legacy(&case, &key)?;
    let rejected = Ec2Evidence {
        observation: None,
        ..valid
    };
    let counterexample = case.evidence(
        &key,
        CURRENT_TYPE,
        Some(CURRENT_TYPE),
        Some(legacy_window()),
        Some(hours(500)?),
        None,
        None,
    )?;
    assert_valid_adverse_counterexample_and_recovery(
        CheckId::LegacyGenerationPriceGap,
        &valid,
        &rejected,
        &counterexample,
        &key,
        b"aws.ec2.instance-description+aws.pricing.offer-file",
        "18.5000000000",
    )
}

#[test]
fn burstable_stale_consumer_sequence_recovers_after_rejection() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(&region, [(CURRENT_SKU, BURSTABLE_TYPE, BURSTABLE_RATE)])?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let valid = full_burstable(&case, &key)?;
    let rejected = Ec2Evidence {
        observation: None,
        ..valid
    };
    let counterexample = Ec2Evidence {
        deployed_instance_type: LEGACY_TYPE,
        ..valid
    };
    assert_valid_adverse_counterexample_and_recovery(
        CheckId::BurstableCreditPremium,
        &valid,
        &rejected,
        &counterexample,
        &key,
        b"aws.ec2.instance-description+aws.cur.line-item",
        "2.0000000000",
    )
}

#[test]
fn burstable_threshold_exact_and_either_side() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(&region, [(CURRENT_SKU, BURSTABLE_TYPE, BURSTABLE_RATE)])?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let expectations = [
        (
            19,
            Classification::BelowThreshold {
                delta_scaled: 19 * SURPLUS_CREDIT_RATE_SCALED,
            },
        ),
        (
            20,
            Classification::Priced {
                savings_scaled: UNIT_SCALED,
            },
        ),
        (
            21,
            Classification::Priced {
                savings_scaled: 21 * SURPLUS_CREDIT_RATE_SCALED,
            },
        ),
    ];

    for (hour_count, expected) in expectations {
        let evidence = case.evidence(
            &key,
            BURSTABLE_TYPE,
            None,
            Some(legacy_window()),
            None,
            Some(credit_charge(
                hours(hour_count)?,
                SURPLUS_CREDIT_RATE_SCALED,
                Currency::USD,
                Unit::Hours,
            )?),
            None,
        )?;
        let outcome = wec203::assess_one(CheckId::BurstableCreditPremium, &evidence);
        assert_eq!(outcome.classification, expected);
        let expected_savings = match expected {
            Classification::Priced { savings_scaled } => Some(savings_scaled),
            _ => None,
        };
        assert_eq!(savings_of(&outcome), expected_savings);
        assert_eq!(
            wec203::priced_component(CheckId::BurstableCreditPremium, &evidence)
                .map(|component| component.amount().scaled_units()),
            expected_savings,
        );
    }
    Ok(())
}

fn assert_conflicting_duplicate_recovers(
    check: CheckId,
    valid: &Ec2Evidence<'_>,
    conflicting: &Ec2Evidence<'_>,
    key: &ResourceKey,
    source: &[u8],
    expected_amount: &str,
) -> Result<(), Box<dyn Error>> {
    let (accepted, accepted_csv) = publish_batch(check, std::slice::from_ref(valid), key, source)?;
    assert!(matches!(accepted, Classification::Priced { .. }));
    let accepted_suffix = format!("123456789012,{expected_amount},USD,monthly,known\r\n");
    assert!(accepted_csv.ends_with(accepted_suffix.as_str()));

    let error = publish_batch(check, &[*valid, *conflicting], key, source)
        .expect_err("conflicting duplicate evidence was accepted");
    assert_eq!(
        error.downcast_ref::<wec203::EvidenceBatchError>(),
        Some(&wec203::EvidenceBatchError::ConflictingDuplicateEvidence),
    );

    let (recovered, recovered_csv) =
        publish_batch(check, std::slice::from_ref(valid), key, source)?;
    assert_eq!(recovered, accepted);
    assert_eq!(recovered_csv, accepted_csv);
    Ok(())
}

#[test]
fn deployed_type_and_raw_window_conflicts_reject_then_recover() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (CURRENT_SKU, BURSTABLE_TYPE, BURSTABLE_RATE),
            ("SYNT3A", "t3a.small", BURSTABLE_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let valid = full_burstable(&case, &key)?;
    let source = b"aws.ec2.instance-description+aws.cur.line-item";

    let other_deployed = Ec2Evidence {
        deployed_instance_type: "t3a.small",
        ..valid
    };
    assert_eq!(
        wec203::assess_all(&valid),
        wec203::assess_all(&other_deployed)
    );
    assert_conflicting_duplicate_recovers(
        CheckId::BurstableCreditPremium,
        &valid,
        &other_deployed,
        &key,
        source,
        "2.0000000000",
    )?;

    let shifted_window = Ec2Evidence {
        observation: Some(ObservationWindow {
            start_ms: 1_000,
            end_ms: 2_592_001_000,
        }),
        ..valid
    };
    assert_eq!(
        wec203::assess_all(&valid),
        wec203::assess_all(&shifted_window)
    );
    assert_conflicting_duplicate_recovers(
        CheckId::BurstableCreditPremium,
        &valid,
        &shifted_window,
        &key,
        source,
        "2.0000000000",
    )
}

#[test]
fn conflicting_duplicate_evidence_returns_no_partial_results() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(&region, [(CURRENT_SKU, BURSTABLE_TYPE, BURSTABLE_RATE)])?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let valid = full_burstable(&case, &key)?;
    let rejected = Ec2Evidence {
        observation: None,
        ..valid
    };
    assert!(matches!(
        wec203::assess_many(&[valid, rejected]),
        Err(wec203::EvidenceBatchError::ConflictingDuplicateEvidence),
    ));
    let recovered = wec203::assess_many(&[valid])?;
    assert_eq!(total(&recovered), Some(2 * UNIT_SCALED));
    Ok(())
}
