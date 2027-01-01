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
        .find(|outcome| outcome.check_id() == check)
        .ok_or("assessment did not return the requested check")?;
    let finding = finding_for_check(
        check,
        source,
        outcome.subject_key().as_bytes(),
        outcome.evidence_period(),
    )?;
    let (view, _) = view_of(&finding, key, source)?;
    let safe = safe_report_of(&view)?;
    let csv = wec203::encode_assessment_batch(
        &view,
        &safe,
        evidence,
        "USD",
        Wec203BillingPeriod::Monthly,
    )?;
    Ok((outcome.classification(), csv))
}

fn assert_valid_adverse_counterexample_and_recovery(
    check: CheckId,
    valid: &Ec2Evidence<'_>,
    rejected: &Ec2Evidence<'_>,
    counterexample: &Ec2Evidence<'_>,
    key: &ResourceKey,
    source: &[u8],
    expected_amount: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let (accepted, accepted_csv) = publish(check, valid, key, source)?;
    let (expected_classification, expected_suffix) = match (check, expected_amount) {
        (CheckId::LegacyGenerationPriceGap, Some(amount)) => {
            (true, format!("123456789012,{amount},USD,monthly,known\r\n"))
        }
        (CheckId::BurstableCreditPremium, None) => {
            (false, "123456789012,,USD,monthly,unknown\r\n".to_owned())
        }
        _ => return Err("expected amount contract does not match check ID".into()),
    };
    ensure_eq!(
        matches!(accepted, Classification::Priced { .. }),
        expected_classification
    );
    ensure!(accepted_csv.ends_with(expected_suffix.as_str()));

    let (resolved_rejected, rejected_csv) = publish(check, rejected, key, source)?;
    ensure_eq!(
        resolved_rejected,
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    );
    ensure!(
        rejected_csv.ends_with("123456789012,,USD,monthly,unknown\r\n"),
        "rejected input retained a prior amount: {rejected_csv}",
    );

    let (resolved_counterexample, counterexample_csv) =
        publish(check, counterexample, key, source)?;
    ensure_eq!(resolved_counterexample, Classification::NotEligible);
    ensure_eq!(
        counterexample_csv,
        "account,amount,currency,period,coverage\r\n"
    );

    let (recovered, recovered_csv) = publish(check, valid, key, source)?;
    ensure_eq!(recovered, accepted);
    ensure_eq!(recovered_csv, accepted_csv);
    Ok(())
}

#[test]
fn duplicate_batch_publication_emits_one_row_per_check() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
            ("SYNBURSTABLE", BURSTABLE_TYPE, BURSTABLE_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let legacy = full_legacy(&case, &key)?;
    let (legacy_result, legacy_csv) = publish_batch(
        CheckId::LegacyGenerationPriceGap,
        std::slice::from_ref(&legacy),
        &key,
        b"aws.ec2.instance-description+aws.pricing.offer-file",
    )?;
    ensure!(matches!(legacy_result, Classification::Priced { .. }));
    ensure_eq!(
        legacy_csv.lines().count(),
        2,
        "header plus one legacy row: {legacy_csv}"
    );
    ensure!(legacy_csv.ends_with("123456789012,18.5000000000,USD,monthly,known\r\n"));

    let burstable = full_burstable(&case, &key)?;
    let (burst_result, burst_csv) = publish_batch(
        CheckId::BurstableCreditPremium,
        std::slice::from_ref(&burstable),
        &key,
        b"aws.ec2.instance-description+aws.cur.line-item",
    )?;
    ensure_eq!(
        burst_result,
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
    );
    ensure_eq!(
        burst_csv.lines().count(),
        2,
        "header plus one burstable row: {burst_csv}"
    );
    ensure!(burst_csv.ends_with("123456789012,,USD,monthly,unknown\r\n"));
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
        ..valid.clone()
    };
    let counterexample = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: CURRENT_TYPE,
        },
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
        Some("18.5000000000"),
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
        ..valid.clone()
    };
    let counterexample = Ec2Evidence {
        inventory_observation: super::instance_observation(&key, CURRENT_TYPE)?,
        deployed_instance_type: CURRENT_TYPE,
        ..valid.clone()
    };
    assert_valid_adverse_counterexample_and_recovery(
        CheckId::BurstableCreditPremium,
        &valid,
        &rejected,
        &counterexample,
        &key,
        b"aws.ec2.instance-description+aws.cur.line-item",
        None,
    )
}

#[test]
fn caller_credit_quotes_never_cross_pricing_threshold() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(&region, [(CURRENT_SKU, BURSTABLE_TYPE, BURSTABLE_RATE)])?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    for charge_scaled in [UNIT_SCALED - 1, UNIT_SCALED, UNIT_SCALED + 1] {
        ensure_eq!(
            classify_burst_quote_at_threshold(charge_scaled)?,
            Classification::NotAssessed(NotAssessedReason::MissingCreditCharge),
        );
        let evidence = case.evidence(
            EvidenceSubject {
                resource: &key,
                deployed: BURSTABLE_TYPE,
            },
            Some(BURSTABLE_ALTERNATIVE_TYPE),
            Some(legacy_window()),
            Some(hours(40)?),
            Some(credit_charge(
                hours(40)?,
                charge_scaled,
                Currency::USD,
                Unit::Hours,
            )?),
            None,
        )?;
        let outcome = wec203::assess_one(CheckId::BurstableCreditPremium, &evidence);
        ensure_eq!(
            outcome.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
        );
        ensure_eq!(outcome.savings_scaled(), None);
        ensure_eq!(
            wec203::priced_component(CheckId::BurstableCreditPremium, &evidence),
            None,
        );
        let (_, csv) = publish(
            CheckId::BurstableCreditPremium,
            &evidence,
            &key,
            b"aws.ec2.instance-description+aws.cur.line-item",
        )?;
        ensure!(csv.ends_with("123456789012,,USD,monthly,unknown\r\n"));
    }
    Ok(())
}

#[test]
fn burstable_caller_quote_stays_unpriced_after_duplicate_conflict_and_recovers()
-> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(&region, [(CURRENT_SKU, BURSTABLE_TYPE, BURSTABLE_RATE)])?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let mut valid = full_burstable(&case, &key)?;
    valid.credit = Some(credit_charge(
        hours(40)?,
        UNIT_SCALED + 1,
        Currency::USD,
        Unit::Hours,
    )?);
    ensure_eq!(
        wec203::assess_one(CheckId::BurstableCreditPremium, &valid).classification(),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
    );
    ensure_eq!(
        classify_burst_quote_at_threshold(UNIT_SCALED + 1)?,
        Classification::NotAssessed(NotAssessedReason::MissingCreditCharge),
    );
    let conflicting = Ec2Evidence {
        observation: None,
        ..valid.clone()
    };
    assert_conflicting_duplicate_recovers(
        CheckId::BurstableCreditPremium,
        &valid,
        &conflicting,
        &key,
        b"aws.ec2.instance-description+aws.cur.line-item",
        None,
    )
}

#[test]
fn burstable_caller_quote_stays_unpriced_after_invalid_observation_and_recovers()
-> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(&region, [(CURRENT_SKU, BURSTABLE_TYPE, BURSTABLE_RATE)])?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let mut valid = full_burstable(&case, &key)?;
    valid.credit = Some(credit_charge(
        hours(40)?,
        UNIT_SCALED + 1,
        Currency::USD,
        Unit::Hours,
    )?);
    let rejected = Ec2Evidence {
        observation: None,
        ..valid.clone()
    };
    let counterexample = Ec2Evidence {
        inventory_observation: super::instance_observation(&key, CURRENT_TYPE)?,
        deployed_instance_type: CURRENT_TYPE,
        ..valid.clone()
    };
    assert_valid_adverse_counterexample_and_recovery(
        CheckId::BurstableCreditPremium,
        &valid,
        &rejected,
        &counterexample,
        &key,
        b"aws.ec2.instance-description+aws.cur.line-item",
        None,
    )
}

fn classify_burst_quote_at_threshold(
    charge_scaled: i128,
) -> Result<Classification, Box<dyn Error>> {
    let deployed = wec203::profile_for(BURSTABLE_TYPE).ok_or("test burstable type is invalid")?;
    let target = wec203::profile_for(BURSTABLE_ALTERNATIVE_TYPE);
    let facts = wec203::core::EvidenceFacts {
        observation: Some(legacy_window()),
        credit_hours_scaled: Some(40 * UNIT_SCALED),
        credit_cost_scaled: Some(charge_scaled),
        ..wec203::core::EvidenceFacts::default()
    };
    Ok(wec203::core::classify(
        CheckId::BurstableCreditPremium,
        deployed,
        target,
        facts,
        CONFIG,
    )
    .classification)
}

fn assert_conflicting_duplicate_recovers(
    check: CheckId,
    valid: &Ec2Evidence<'_>,
    conflicting: &Ec2Evidence<'_>,
    key: &ResourceKey,
    source: &[u8],
    expected_amount: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let (accepted, accepted_csv) = publish_batch(check, std::slice::from_ref(valid), key, source)?;
    let expected_suffix = match (check, expected_amount) {
        (CheckId::LegacyGenerationPriceGap, Some(amount)) => {
            ensure!(matches!(accepted, Classification::Priced { .. }));
            format!("123456789012,{amount},USD,monthly,known\r\n")
        }
        (CheckId::BurstableCreditPremium, None) => {
            ensure_eq!(
                accepted,
                Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
            );
            "123456789012,,USD,monthly,unknown\r\n".to_owned()
        }
        _ => return Err("expected amount contract does not match check ID".into()),
    };
    ensure!(accepted_csv.ends_with(expected_suffix.as_str()));

    let error = match publish_batch(check, &[valid.clone(), conflicting.clone()], key, source) {
        Ok(_) => return Err("conflicting duplicate evidence was accepted".into()),
        Err(error) => error,
    };
    ensure_eq!(
        error.downcast_ref::<wec203::EvidenceBatchError>(),
        Some(&wec203::EvidenceBatchError::ConflictingDuplicateEvidence),
    );

    let (recovered, recovered_csv) =
        publish_batch(check, std::slice::from_ref(valid), key, source)?;
    ensure_eq!(recovered, accepted);
    ensure_eq!(recovered_csv, accepted_csv);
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
        inventory_observation: super::instance_observation(&key, "t3a.small")?,
        deployed_instance_type: "t3a.small",
        ..valid.clone()
    };
    ensure_eq!(
        wec203::assess_all(&valid),
        wec203::assess_all(&other_deployed)
    );
    assert_conflicting_duplicate_recovers(
        CheckId::BurstableCreditPremium,
        &valid,
        &other_deployed,
        &key,
        source,
        None,
    )?;

    let shifted_window = Ec2Evidence {
        observation: Some(ObservationWindow {
            start_ms: 1_000,
            end_ms: 2_592_001_000,
        }),
        ..valid.clone()
    };
    ensure_eq!(
        wec203::assess_all(&valid),
        wec203::assess_all(&shifted_window)
    );
    assert_conflicting_duplicate_recovers(
        CheckId::BurstableCreditPremium,
        &valid,
        &shifted_window,
        &key,
        source,
        None,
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
        ..valid.clone()
    };
    let conflicting = [valid.clone(), rejected];
    ensure!(matches!(
        wec203::assess_many(&conflicting),
        Err(wec203::EvidenceBatchError::ConflictingDuplicateEvidence),
    ));
    let recovered = wec203::assess_many(std::slice::from_ref(&valid))?;
    ensure_eq!(total(&recovered), Some(0));
    Ok(())
}
