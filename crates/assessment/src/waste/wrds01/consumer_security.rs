fn assert_same_id_transfer_denied<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &RdsAssessment,
) -> Result<(), Box<dyn std::error::Error>> {
    assert!(current_recommendations(view, assessment).is_empty());
    let finding = view
        .sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .next()
        .copied()
        .ok_or_else(|| std::io::Error::other("bound victim finding missing"))?;
    let forged = SavingsRecommendation {
        check: CheckId::ZeroConnectionInstance,
        finding,
        outcome: SavingsOutcome::Priced {
            monthly_savings_micros: 1,
        },
    };
    assert_eq!(
        savings_input(
            view,
            assessment,
            &forged,
            Some("0.000001"),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    Ok(())
}

#[test]
fn historical_finding_never_prices_even_when_still_current()
-> Result<(), Box<dyn std::error::Error>> {
    let key = rds_resource("AWS::RDS::DBInstance", "db-0abc1234")?;
    let old = rds_finding(
        CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        "db-0abc1234",
        b"cur://rds",
        rds_test_basis(CheckId::ZeroConnectionInstance),
        23,
        17,
    )?;
    let new = rds_finding(
        CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        "db-0abc1234",
        b"cur://rds",
        rds_test_basis(CheckId::ZeroConnectionInstance),
        24,
        18,
    )?;
    let other_key = rds_resource("AWS::RDS::DBInstance", "db-0abc0001")?;
    let other = rds_finding(
        CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        "db-0abc0001",
        b"cur://rds",
        rds_test_basis(CheckId::ZeroConnectionInstance),
        25,
        19,
    )?;
    let keys = [key.clone()];
    let duplicate_keys = [key, other_key];
    let old_findings = [&old];
    let duplicate_findings = [&old, &other];
    let new_findings = [&new];
    let mut builder = ViewBuilder::new();
    put_section(&mut builder, "rds-a", &old_findings, &keys, false)?;
    put_section(
        &mut builder,
        "rds-b",
        &duplicate_findings,
        &duplicate_keys,
        false,
    )?;
    put_section(&mut builder, "rds-a", &new_findings, &keys, true)?;
    let view = builder.finish();
    let mut input = zero_connection_input("db-0abc1234", 1);
    input.binding.evidence_reference = EvidenceReference::from_bytes([24; 32]);
    input.binding.period = 18;
    input.binding.stable_id = new.stable_id();
    let assessment = assess_rds(&view, &request(vec![input], RdsRates::resolved(1)));

    let current = current_recommendations(&view, &assessment);
    assert_eq!(current.len(), 1);
    let inner_current = current
        .first()
        .ok_or_else(|| std::io::Error::other("current recommendation missing"))?;
    assert_eq!(inner_current.evidence_period(), 18);
    let replacement = view
        .section("rds-a")
        .ok_or_else(|| std::io::Error::other("replacement section missing"))?;
    let replacement_finding = replacement
        .findings()
        .first()
        .ok_or_else(|| std::io::Error::other("replacement finding missing"))?;
    assert_eq!(inner_current.finding, *replacement_finding);
    assert_eq!(
        recommendations(&view, &assessment).as_slice(),
        std::slice::from_ref(inner_current)
    );

    let stale_finding = view
        .section("rds-b")
        .ok_or_else(|| std::io::Error::other("old current section missing"))?
        .findings()
        .iter()
        .copied()
        .find(|finding| finding.finding().period() == 17)
        .ok_or_else(|| std::io::Error::other("old finding no longer current"))?;
    let historical_finding = view
        .historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .find(|finding| finding.finding().period() == 17)
        .ok_or_else(|| std::io::Error::other("old finding is not historical"))?;
    assert_ne!(stale_finding.rank(), historical_finding.rank());
    assert!(crate::waste::live_consumer::is_historical(
        &view,
        &stale_finding
    ));
    let stale = SavingsRecommendation {
        check: CheckId::ZeroConnectionInstance,
        finding: stale_finding,
        outcome: SavingsOutcome::Priced {
            monthly_savings_micros: 1,
        },
    };
    let stale_amount = priced_amount_text(&stale);
    assert!(
        savings_input(
            &view,
            &assessment,
            &stale,
            stale_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );

    let new_amount = priced_amount_text(inner_current);
    assert!(
        savings_input(
            &view,
            &assessment,
            inner_current,
            new_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
    );
    assert!(
        savings_input(
            &view,
            &assessment,
            inner_current,
            Some("999.00"),
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn bound_production_rate_publishes_only_for_its_bound_resource()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = rds_resource("AWS::RDS::DBInstance", "db-0abc1234")?;
    let finding = rds_finding(
        CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        "db-0abc1234",
        b"cur://rds",
        rds_test_basis(CheckId::ZeroConnectionInstance),
        23,
        17,
    )?;
    let keys = [resource.clone()];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let input = zero_connection_input("db-0abc1234", 1);
    let dimensions = [
        ("instanceType", "db.m6g.large"),
        ("regionCode", "us-east-1"),
    ];
    let bytes = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"SKU-RDS":{"sku":"SKU-RDS","productFamily":"Database Instance","attributes":{"instanceType":"db.m6g.large","regionCode":"us-east-1"}},"SKU-RDS-ALT":{"sku":"SKU-RDS-ALT","productFamily":"Database Instance","attributes":{"instanceType":"db.m6g.medium","regionCode":"us-east-1"}}},"terms":{"OnDemand":{"SKU-RDS":{"SKU-RDS.term":{"sku":"SKU-RDS","offerTermCode":"term","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"SKU-RDS.term.hourly":{"rateCode":"SKU-RDS.term.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.096"}}}}},"SKU-RDS-ALT":{"SKU-RDS-ALT.term":{"sku":"SKU-RDS-ALT","offerTermCode":"term","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"SKU-RDS-ALT.term.hourly":{"rateCode":"SKU-RDS-ALT.term.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.05"}}}}}}}}"#;
    let index = crate::prices::p02::ingest_offer_file(
        inventory_fleet_core::Partition::Aws,
        inventory_core::inventory::Region::parse("us-east-1")?,
        bytes,
    )?;
    let at = crate::prices::p02::PriceInstant::parse("2026-03-01T00:00:00Z")?;
    let rates = RdsRates::from_price_index(
        &index,
        &resource,
        RdsOfferQuery {
            sku: "SKU-RDS",
            dimensions: &dimensions,
            dimension_code: "SKU-RDS.term.hourly",
        },
        RdsOfferQuery {
            sku: "SKU-RDS-ALT",
            dimensions: &[
                ("instanceType", "db.m6g.medium"),
                ("regionCode", "us-east-1"),
            ],
            dimension_code: "SKU-RDS-ALT.term.hourly",
        },
        at,
    )
    .map_err(|error| std::io::Error::other(format!("{error:?}")))?;
    let authority = rates
        .authority()
        .ok_or_else(|| std::io::Error::other("resolved rate missing authority"))?;
    assert_eq!(authority.resource(), &resource);
    assert_eq!(authority.region(), "us-east-1");
    assert_eq!(authority.sku(), "SKU-RDS");
    assert_eq!(authority.currency(), *b"USD");
    assert_eq!(authority.unit(), crate::prices::p01::Unit::Hours);
    assert_eq!(
        authority.dimensions(),
        &[
            ("instanceType".to_owned(), "db.m6g.large".to_owned()),
            ("regionCode".to_owned(), "us-east-1".to_owned())
        ]
    );
    assert_eq!(
        authority.index_date(),
        crate::prices::p01::PriceDate::new(2026, 3, 1)?
    );
    assert!(authority.rate_date() <= authority.index_date());
    assert!(authority.index_sha256().iter().any(|byte| *byte != 0));
    let assessment = assess_rds(&view, &request(vec![input.clone()], rates.clone()));
    assert_eq!(assessment.priced_total_monthly_savings(), 69_120_000);
    assert_eq!(assessment.publication().len(), 1);
    let accepted_csv = consume_assessment(&view, &assessment, true)?;
    assert!(accepted_csv.contains(",69.120000,USD,monthly,known\r\n"));
    let other = rds_resource("AWS::RDS::DBInstance", "db-other")?;
    let mut foreign = input.clone();
    foreign.binding.resource = other;
    let rejected = assess_rds(&view, &request(vec![foreign], rates.clone()));
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    assert!(rejected.publication().is_empty());
    let rejected_csv = consume_assessment(&view, &rejected, true)?;
    assert_eq!(rejected_csv, SAVINGS_CSV_HEADER);
    let recovered = assess_rds(&view, &request(vec![input], rates));
    assert_eq!(recovered.priced_total_monthly_savings(), 69_120_000);
    assert_eq!(recovered.publication().len(), 1);
    let recovered_csv = consume_assessment(&view, &recovered, true)?;
    assert_eq!(recovered_csv, accepted_csv);
    Ok(())
}

#[test]
fn forged_priced_outcomes_are_rejected_at_the_consumer_boundary()
-> Result<(), Box<dyn std::error::Error>> {
    let key = rds_resource("AWS::RDS::DBInstance", "db-0abc1234")?;
    let finding = rds_finding(
        CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        "db-0abc1234",
        b"cur://rds",
        rds_test_basis(CheckId::ZeroConnectionInstance),
        23,
        17,
    )?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let assessment = assess_rds(
        &view,
        &request(
            vec![zero_connection_input("db-0abc1234", 1)],
            RdsRates::resolved(1),
        ),
    );
    let current = current_recommendations(&view, &assessment);
    assert_eq!(current.len(), 1);
    let authentic_amount = priced_amount_text(&current[0]);
    assert_eq!(authentic_amount.as_deref(), Some("0.000001"));
    assert!(
        savings_input(
            &view,
            &assessment,
            current
                .first()
                .ok_or_else(|| std::io::Error::other("current recommendation missing"))?,
            authentic_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
    );

    for (micros, amount) in [(0, "0.00"), (-1, "-0.000001"), (999, "999.00")] {
        let forged = SavingsRecommendation {
            check: current[0].check,
            finding: current[0].finding,
            outcome: SavingsOutcome::Priced {
                monthly_savings_micros: micros,
            },
        };
        if micros <= 0 {
            assert_eq!(priced_amount_text(&forged), None);
        }
        assert_eq!(
            savings_input(
                &view,
                &assessment,
                &forged,
                Some(amount),
                "USD",
                BillingPeriod::Monthly,
            ),
            Err(SavingsInputError::InvalidAmount)
        );
    }
    Ok(())
}

#[test]
fn stale_amounts_are_rejected_after_authentic_repricing() -> Result<(), Box<dyn std::error::Error>>
{
    let key = rds_resource("AWS::RDS::DBInstance", "db-0abc1234")?;
    let finding = rds_finding(
        CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        "db-0abc1234",
        b"cur://rds",
        rds_test_basis(CheckId::ZeroConnectionInstance),
        23,
        17,
    )?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let input = zero_connection_input("db-0abc1234", 1);
    let previous_assessment =
        assess_rds(&view, &request(vec![input.clone()], RdsRates::resolved(1)));
    let current_assessment = assess_rds(&view, &request(vec![input], RdsRates::resolved(2)));
    let previous = current_recommendations(&view, &previous_assessment);
    let current = current_recommendations(&view, &current_assessment);
    assert_eq!(previous.len(), 1);
    assert_eq!(current.len(), 1);
    let stale_amount = priced_amount_text(&previous[0]);
    let current_amount = priced_amount_text(&current[0]);
    assert_eq!(stale_amount.as_deref(), Some("0.000001"));
    assert_eq!(current_amount.as_deref(), Some("0.000002"));

    assert_eq!(
        savings_input(
            &view,
            &current_assessment,
            current
                .first()
                .ok_or_else(|| std::io::Error::other("current recommendation missing"))?,
            stale_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    assert_eq!(
        savings_input(
            &view,
            &current_assessment,
            &previous[0],
            stale_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    assert!(
        savings_input(
            &view,
            &current_assessment,
            current
                .first()
                .ok_or_else(|| std::io::Error::other("current recommendation missing"))?,
            current_amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
    );
    Ok(())
}

#[test]
fn same_id_cross_account_and_source_cannot_transfer_finding()
-> Result<(), Box<dyn std::error::Error>> {
    let key = rds_resource("AWS::RDS::DBInstance", "db-0abc1234")?;
    let finding = rds_finding(
        CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        "db-0abc1234",
        b"cur://rds",
        rds_test_basis(CheckId::ZeroConnectionInstance),
        23,
        17,
    )?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;

    let mut cross_account_input = zero_connection_input("db-0abc1234", 1);
    cross_account_input.binding.resource.account =
        AccountId::parse("210987654321").expect("other account");
    let cross_account = assess_rds(
        &view,
        &request(vec![cross_account_input], RdsRates::resolved(1)),
    );

    let mut cross_source_input = zero_connection_input("db-0abc1234", 1);
    cross_source_input.binding.source = "cur://other".to_string();
    cross_source_input.binding.stable_id = rds_finding(
        CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        "db-0abc1234",
        b"cur://other",
        rds_test_basis(CheckId::ZeroConnectionInstance),
        23,
        17,
    )
    .expect("other source stable identity")
    .stable_id();
    let cross_source = assess_rds(
        &view,
        &request(vec![cross_source_input], RdsRates::resolved(1)),
    );

    assert_same_id_transfer_denied(&view, &cross_account)?;
    assert_same_id_transfer_denied(&view, &cross_source)?;
    Ok(())
}

#[test]
fn same_id_cross_region_and_kind_cannot_transfer_finding() -> Result<(), Box<dyn std::error::Error>>
{
    let key = rds_resource("AWS::RDS::DBInstance", "db-0abc1234")?;
    let finding = rds_finding(
        CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        "db-0abc1234",
        b"cur://rds",
        rds_test_basis(CheckId::ZeroConnectionInstance),
        23,
        17,
    )?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;

    let mut cross_region_input = zero_connection_input("db-0abc1234", 1);
    cross_region_input.binding.resource.region = Region::parse("us-west-2").expect("other region");
    let cross_region = assess_rds(
        &view,
        &request(vec![cross_region_input], RdsRates::resolved(1)),
    );

    let mut cross_kind_input = zero_connection_input("db-0abc1234", 1);
    cross_kind_input.binding.resource.kind =
        Kind::parse("AWS::RDS::DBCluster").expect("other resource kind");
    let cross_kind = assess_rds(
        &view,
        &request(vec![cross_kind_input], RdsRates::resolved(1)),
    );

    assert_same_id_transfer_denied(&view, &cross_region)?;
    assert_same_id_transfer_denied(&view, &cross_kind)?;
    Ok(())
}

#[test]
fn same_id_different_stable_evidence_cannot_transfer_finding()
-> Result<(), Box<dyn std::error::Error>> {
    let key = rds_resource("AWS::RDS::DBInstance", "db-0abc1234")?;
    let finding = rds_finding(
        CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        "db-0abc1234",
        b"cur://rds",
        rds_test_basis(CheckId::ZeroConnectionInstance),
        23,
        17,
    )?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;

    let mut other_reference_input = zero_connection_input("db-0abc1234", 1);
    other_reference_input.binding.evidence_reference = EvidenceReference::from_bytes([99; 32]);
    let other_reference = assess_rds(
        &view,
        &request(vec![other_reference_input], RdsRates::resolved(1)),
    );

    let mut other_period_input = zero_connection_input("db-0abc1234", 1);
    other_period_input.binding.period = 18;
    let other_period = assess_rds(
        &view,
        &request(vec![other_period_input], RdsRates::resolved(1)),
    );

    let mut other_stable_input = zero_connection_input("db-0abc1234", 1);
    other_stable_input.binding.stable_id = rds_finding_version(
        CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        b"2",
        "db-0abc1234",
        b"cur://rds",
        rds_test_basis(CheckId::ZeroConnectionInstance),
        23,
        17,
    )
    .expect("other rule version stable identity")
    .stable_id();
    let other_stable = assess_rds(
        &view,
        &request(vec![other_stable_input], RdsRates::resolved(1)),
    );

    for assessment in [other_reference, other_period, other_stable] {
        assert_same_id_transfer_denied(&view, &assessment)?;
    }
    Ok(())
}

#[test]
fn conflicting_authentic_observations_are_order_independent_and_recover() {
    let subject = "db-0abc1234";
    let authentic = zero_connection_input(subject, 1);
    let finding = rds_finding_for_input(&authentic).expect("current finding");
    let keys = [authentic.binding.resource.clone()];
    let findings = [&finding];
    let view = view_for(&findings, &keys).expect("current view");
    let mut active = authentic.clone();
    active.evidence.connections = 3;

    let accepted = assess_rds(
        &view,
        &request(vec![authentic.clone()], RdsRates::resolved(1)),
    );
    let accepted_csv = consume_assessment(&view, &accepted, true).expect("accepted report");
    assert_eq!(accepted.priced_total_monthly_savings(), 1);
    assert!(accepted_csv.contains(",0.000001,USD,monthly,known\r\n"));

    for inputs in [
        vec![authentic.clone(), active.clone()],
        vec![active.clone(), authentic.clone()],
    ] {
        let assessment = assess_rds(&view, &request(inputs, RdsRates::resolved(1)));
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(assessment.items()[0].binding, authentic.binding);
        assert_eq!(assessment.items()[0].evidence, authentic.evidence);
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        assert!(assessment.publication().is_empty());
        assert_eq!(current_recommendations(&view, &assessment).len(), 1);
        assert_eq!(
            consume_assessment(&view, &assessment, true).expect("conflict report"),
            SAVINGS_CSV_HEADER
        );
    }

    let replay = assess_rds(
        &view,
        &request(
            vec![authentic.clone(), authentic.clone()],
            RdsRates::resolved(1),
        ),
    );
    assert_eq!(replay, accepted);
    assert_eq!(
        consume_assessment(&view, &replay, true).expect("replay report"),
        accepted_csv
    );

    let recovered = assess_rds(&view, &request(vec![authentic], RdsRates::resolved(1)));
    assert_eq!(recovered, accepted);
    assert_eq!(
        consume_assessment(&view, &recovered, true).expect("recovered report"),
        accepted_csv
    );
}

#[test]
fn identical_local_resource_ids_in_distinct_accounts_remain_distinct()
-> Result<(), Box<dyn std::error::Error>> {
    let first = zero_connection_input("db-0abc1234", 1);
    let mut second_key = first.binding.resource.clone();
    second_key.account = AccountId::parse("210987654321")?;
    let second_finding = Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        rule_version: b"1",
        subject_key: b"db-0abc1234",
        evidence_source: b"cur://rds",
        evidence_reference: EvidenceReference::from_bytes([23; 32]),
        period: 17,
        envelope: Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/210987654321")?,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 1_735_689_600_000,
            confidence_permille: 1000,
            amount_basis: rds_test_basis(CheckId::ZeroConnectionInstance),
        })?,
    })?;
    let first_finding = rds_finding_for_input(&first)?;
    let keys = [first.binding.resource.clone(), second_key.clone()];
    let findings = [&first_finding, &second_finding];
    let view = view_for(&findings, &keys)?;

    let mut second = first.clone();
    second.binding.resource = second_key.clone();
    second.binding.stable_id = second_finding.stable_id();
    assert_eq!(first.binding.stable_id, second.binding.stable_id);
    let assessment = assess_rds(
        &view,
        &request(vec![first.clone(), second.clone()], RdsRates::resolved(1)),
    );
    assert_eq!(assessment.items().len(), 2);
    assert_eq!(assessment.priced_total_monthly_savings(), 2);
    assert!(
        assessment
            .items()
            .iter()
            .any(|item| item.binding == first.binding)
    );
    assert!(
        assessment
            .items()
            .iter()
            .any(|item| item.binding == second.binding)
    );

    let recommendations = current_recommendations(&view, &assessment);
    assert_eq!(recommendations.len(), 2);
    assert!(
        recommendations
            .iter()
            .any(|recommendation| { recommendation.finding.resource() == &first.binding.resource })
    );
    assert!(
        recommendations
            .iter()
            .any(|recommendation| recommendation.finding.resource() == &second_key)
    );
    let csv = consume_assessment(&view, &assessment, true)?;
    assert!(csv.contains("123456789012,0.000001,USD,monthly,known\r\n"));
    assert!(csv.contains("210987654321,0.000001,USD,monthly,known\r\n"));
    Ok(())
}

fn security_rates_for(check: CheckId) -> RdsRates {
    match check {
        CheckId::ZeroConnectionInstance => RdsRates::resolved(1),
        CheckId::LowCpuMemoryHeadroom => RdsRates::resolved_with_alternative(2, 1),
    }
}

#[derive(Clone, Copy)]
enum DuplicateChange {
    Period,
    EvidenceReference,
}

fn forged_duplicate_input(authentic_input: &RdsInput, change: DuplicateChange) -> RdsInput {
    let mut forged = authentic_input.clone();
    match change {
        DuplicateChange::Period => forged.binding.period += 1,
        DuplicateChange::EvidenceReference => {
            forged.binding.evidence_reference = EvidenceReference::from_bytes([99; 32]);
        }
    }
    forged
}

fn assert_invalid_duplicate_cannot_suppress(check: CheckId) {
    let (authentic_input, expected_total) = match check {
        CheckId::ZeroConnectionInstance => (zero_connection_input("db-0abc1234", 1), 1),
        CheckId::LowCpuMemoryHeadroom => (low_cpu_input("db-0abc5678", 1), 1),
    };
    let authoritative = [authentic_input.clone()];
    for change in [DuplicateChange::Period, DuplicateChange::EvidenceReference] {
        let forged = forged_duplicate_input(&authentic_input, change);
        assert_eq!(forged.binding.stable_id, authentic_input.binding.stable_id);
        let forged_first = assess_against(
            &request(
                vec![forged.clone(), authentic_input.clone()],
                security_rates_for(check),
            ),
            &authoritative,
        );
        let authentic_first = assess_against(
            &request(
                vec![authentic_input.clone(), forged],
                security_rates_for(check),
            ),
            &authoritative,
        );
        assert_eq!(forged_first, authentic_first);
        let expected = RdsResult {
            binding: authentic_input.binding.clone(),
            check,
            evidence: authentic_input.evidence,
            classification: Classification::Priced {
                monthly_savings: expected_total,
            },
        };
        assert_eq!(forged_first.items(), std::slice::from_ref(&expected));
        assert_eq!(forged_first.publication(), std::slice::from_ref(&expected));
        assert_eq!(forged_first.priced_total_monthly_savings(), expected_total);
    }
}

#[test]
fn invalid_duplicate_cannot_suppress_authentic_publication() {
    for check in [
        CheckId::ZeroConnectionInstance,
        CheckId::LowCpuMemoryHeadroom,
    ] {
        assert_invalid_duplicate_cannot_suppress(check);
    }
}

struct IdentityCase {
    check: CheckId,
    subject: &'static str,
    evidence_byte: u8,
    period: u64,
}

fn identity_case(check: CheckId) -> (IdentityCase, &'static str, i128) {
    let case = match check {
        CheckId::ZeroConnectionInstance => IdentityCase {
            check,
            subject: "db-0abc1234",
            evidence_byte: 23,
            period: 17,
        },
        CheckId::LowCpuMemoryHeadroom => IdentityCase {
            check,
            subject: "db-0abc5678",
            evidence_byte: 24,
            period: 18,
        },
    };
    let kind = "AWS::RDS::DBInstance";
    (case, kind, 1)
}

#[derive(Clone, Copy)]
enum IdentityChange {
    StableId,
    Period,
    EvidenceReference,
}

fn change_identity(
    input: &mut RdsInput,
    case: &IdentityCase,
    change: IdentityChange,
) -> Result<(), Box<dyn std::error::Error>> {
    match change {
        IdentityChange::StableId => {
            input.binding.stable_id = rds_finding_version(
                case.check.as_str().as_bytes(),
                b"2",
                case.subject,
                b"cur://rds",
                rds_test_basis(case.check),
                case.evidence_byte,
                case.period,
            )?
            .stable_id();
        }
        IdentityChange::Period => input.binding.period = case.period + 1,
        IdentityChange::EvidenceReference => {
            input.binding.evidence_reference =
                EvidenceReference::from_bytes([case.evidence_byte + 1; 32]);
        }
    }
    Ok(())
}

fn assert_changed_identity_never_reaches_publication(
    check: CheckId,
) -> Result<(), Box<dyn std::error::Error>> {
    let (case, kind, expected_total) = identity_case(check);
    let key = rds_resource(kind, case.subject)?;
    let finding = rds_finding(
        check.as_str().as_bytes(),
        case.subject,
        b"cur://rds",
        rds_test_basis(check),
        case.evidence_byte,
        case.period,
    )?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let authentic_input = match check {
        CheckId::ZeroConnectionInstance => zero_connection_input(case.subject, 1),
        CheckId::LowCpuMemoryHeadroom => low_cpu_input(case.subject, 1),
    };
    let authentic = assess_rds(
        &view,
        &request(vec![authentic_input.clone()], security_rates_for(check)),
    );
    assert_eq!(authentic.publication().len(), 1);
    assert_eq!(authentic.priced_total_monthly_savings(), expected_total);

    for change in [
        IdentityChange::StableId,
        IdentityChange::Period,
        IdentityChange::EvidenceReference,
    ] {
        let mut input = authentic_input.clone();
        change_identity(&mut input, &case, change)?;
        let assessment = assess_rds(&view, &request(vec![input], RdsRates::resolved(1)));
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        assert!(current_recommendations(&view, &assessment).is_empty());
    }
    Ok(())
}

#[test]
fn changed_stable_period_and_evidence_never_reach_publication()
-> Result<(), Box<dyn std::error::Error>> {
    for check in [
        CheckId::ZeroConnectionInstance,
        CheckId::LowCpuMemoryHeadroom,
    ] {
        assert_changed_identity_never_reaches_publication(check)?;
    }
    Ok(())
}

#[test]
fn priced_savings_require_usd_monthly_metadata() -> Result<(), Box<dyn std::error::Error>> {
    let key = rds_resource("AWS::RDS::DBInstance", "db-0abc1234")?;
    let finding = rds_finding(
        CheckId::ZeroConnectionInstance.as_str().as_bytes(),
        "db-0abc1234",
        b"cur://rds",
        rds_test_basis(CheckId::ZeroConnectionInstance),
        23,
        17,
    )?;
    let keys = [key];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let input = zero_connection_input("db-0abc1234", 1);
    let assessment = assess_rds(&view, &request(vec![input.clone()], RdsRates::resolved(1)));
    let current = current_recommendations(&view, &assessment);
    assert_eq!(current.len(), 1);
    let amount = priced_amount_text(&current[0]);
    assert_eq!(amount.as_deref(), Some("0.000001"));
    assert!(
        savings_input(
            &view,
            &assessment,
            &current[0],
            amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
    );
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            &current[0],
            amount.as_deref(),
            "EUR",
            BillingPeriod::Annual,
        ),
        Err(SavingsInputError::InvalidCurrency)
    );
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            &current[0],
            amount.as_deref(),
            "USD",
            BillingPeriod::Annual,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            &current[0],
            Some("999.00"),
            "EUR",
            BillingPeriod::Annual,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    let unpriced_assessment = assess_rds(&view, &request(vec![input], RdsRates::unresolved()));
    let unpriced = current_recommendations(&view, &unpriced_assessment);
    assert_eq!(unpriced.len(), 1);
    assert_eq!(
        unpriced[0].outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    assert!(
        savings_input(
            &view,
            &unpriced_assessment,
            &unpriced[0],
            None,
            "EUR",
            BillingPeriod::Annual,
        )?
        .is_none()
    );
    Ok(())
}
