const OFFER_TEMPLATE: &str = r#"{"formatVersion":"v1.0","publicationDate":"2026-12-19T00:00:00Z","products":{"ELB":{"sku":"ELB","attributes":{"regionCode":"us-east-1","servicecode":"AWSELB","usagetype":"LoadBalancerUsage"}}},"terms":{"OnDemand":{"ELB":{"ELB.VALID":{"sku":"ELB","offerTermCode":"VALID","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"ELB.VALID.hourly":{"rateCode":"ELB.VALID.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0000000025"}}}}}}}}"#;

fn observation_in_region(id: CheckId, subject: u64, region: &Region) -> Observation<u64> {
    let mut evidence = observation(id, subject);
    evidence.region = RegionBinding::from_region(region).required();
    evidence
}

fn offer_index(rate: &str) -> crate::prices::p02::PriceIndex {
    offer_index_in_region(rate, &Region::parse("us-east-1").required())
}

fn catalog_report(
    observations: &[Observation<u64>],
    index: &crate::prices::p02::PriceIndex,
) -> BalancingReport<u64> {
    assess_priced_report(observations, index).required()
}

fn offer_index_in_region(rate: &str, region: &Region) -> crate::prices::p02::PriceIndex {
    let source = OFFER_TEMPLATE
        .replace("us-east-1", region.as_str())
        .replace("0.0000000025", rate);
    ingest_offer_file(Partition::Aws, region.clone(), source.as_bytes()).required()
}

fn adapt_in_region(
    evidence: &Observation<u64>,
    index: &crate::prices::p02::PriceIndex,
    region: &Region,
) -> Result<Price<u64>, ProvenPriceError> {
    adapt_in_region_query(evidence, index, region, region)
}

fn adapt_in_region_query(
    evidence: &Observation<u64>,
    index: &crate::prices::p02::PriceIndex,
    lookup_region: &Region,
    query_region: &Region,
) -> Result<Price<u64>, ProvenPriceError> {
    let dimensions = [
        ("regionCode", lookup_region.as_str()),
        ("servicecode", "AWSELB"),
        ("usagetype", "LoadBalancerUsage"),
    ];
    proven_price(
        evidence,
        index,
        RateQuery {
            region: query_region,
            sku: "ELB",
            dimensions: &dimensions,
            term_type: "OnDemand",
            dimension_code: HOURLY_RATE_CODE,
            currency: Currency::USD,
            at: PriceInstant::midnight(PriceDate::new(2026, 12, 19).required()),
            tier: 0,
        },
    )
}

fn adapt_with(
    evidence: &Observation<u64>,
    index: &crate::prices::p02::PriceIndex,
    service: &str,
    usage: &str,
    currency: Currency,
    at: PriceInstant,
) -> Result<Price<u64>, ProvenPriceError> {
    let region = Region::parse("us-east-1").required();
    let dimensions = [
        ("regionCode", region.as_str()),
        ("servicecode", service),
        ("usagetype", usage),
    ];
    proven_price(
        evidence,
        index,
        RateQuery {
            region: &region,
            sku: "ELB",
            dimensions: &dimensions,
            term_type: "OnDemand",
            dimension_code: HOURLY_RATE_CODE,
            currency,
            at,
            tier: 0,
        },
    )
}

fn adapt(
    evidence: &Observation<u64>,
    index: &crate::prices::p02::PriceIndex,
) -> Result<Price<u64>, ProvenPriceError> {
    adapt_with(
        evidence,
        index,
        "AWSELB",
        "LoadBalancerUsage",
        Currency::USD,
        PriceInstant::midnight(PriceDate::new(2026, 12, 19).required()),
    )
}

#[test]
fn production_report_keeps_the_listener_unpriced_and_prices_only_the_lb_component() {
    let region = Region::parse("us-east-1").required();
    let index = offer_index_in_region("0.0000000025", &region);
    let listener = observation_in_region(Listener, 77, &region);
    let listener_only = catalog_report(&[listener], &index);
    assert_eq!(listener_only.recommended_savings_minor, 0);
    assert_eq!(listener_only.items.len(), 1);
    assert_eq!(listener_only.items.get(0).required().id(), Listener);
    let Item::Assessed(listener_assessment) = &listener_only.items.get(0).required() else {
        fixture_failure("complete listener evidence must remain an assessed unpriced match");
    };
    assert_eq!(
        listener_assessment.pricing,
        Pricing::Unpriced(U::NoAvoidableCharge)
    );
    assert_eq!(listener_assessment.decision, Decision::NotAssessed);

    let duplicate = observation_in_region(Duplicate, 77, &region);
    let duplicate_only = catalog_report(&[duplicate], &index);
    assert_eq!(duplicate_only.recommended_savings_minor, 25);
    assert_eq!(duplicate_only.items.len(), 1);
    assert_eq!(duplicate_only.items.get(0).required().id(), Duplicate);
    let Item::Assessed(duplicate_assessment) = &duplicate_only.items.get(0).required() else {
        fixture_failure("duplicate footprint must remain an assessed result");
    };
    assert_eq!(
        duplicate_assessment.pricing,
        Pricing::Priced(adapt(&duplicate, &index).required())
    );
    assert_eq!(duplicate_assessment.decision, RemediationRecommended);

    let report = catalog_report(&[listener, duplicate], &index);
    assert_eq!(report.recommended_savings_minor, 25);
    assert_eq!(report.items.len(), 2);
    let listener_item = report
        .items
        .iter()
        .find(|item| item.id() == Listener)
        .required();
    let Item::Assessed(listener_assessment) = listener_item else {
        fixture_failure("complete listener evidence must remain an assessed unpriced match");
    };
    assert_eq!(
        listener_assessment.pricing,
        Pricing::Unpriced(U::NoAvoidableCharge)
    );
    assert_eq!(listener_assessment.decision, Decision::NotAssessed);
    assert_eq!(listener_item.publication(), None);

    let duplicate_item = report
        .items
        .iter()
        .find(|item| item.id() == Duplicate)
        .required();
    assert_eq!(duplicate_item.amount_minor(), Some(25));
    assert_eq!(duplicate_item.publication().required().amount_minor, 25);
}

#[test]
fn production_pricing_adapter_binds_real_offer_product_date_currency_and_amount() {
    for id in CheckId::ALL {
        let mut evidence = observation(id, 77);
        evidence.signal.as_mut().required().billable_quantity_scaled = Some(10 * MONEY_SCALE);
        let index = offer_index("0.0000000025");
        if id == Listener {
            assert_eq!(
                adapt(&evidence, &index),
                Err(ProvenPriceError::NoAvoidableCharge)
            );
            continue;
        }
        let adapted = adapt(&evidence, &index).required();
        let provenance = adapted.rate_provenance.required();
        assert_eq!(adapted.amount_minor, 250);
        assert_eq!(adapted.unit, id.core().price_unit);
        assert_eq!(provenance.source_sha256, *index.source_sha256());
        assert_eq!(provenance.verification, RateVerification::Verified);
        assert_eq!(provenance.product, id.core().price_unit);
        assert_eq!(provenance.currency, *b"USD");
        assert_eq!(provenance.rate_date, RATE_DATE);
        assert_eq!(provenance.interval, INTERVAL);
        assert_eq!(provenance.effective_start, RateDate::new(2026, 1, 1));
        assert_eq!(provenance.effective_end, None);
        assert_eq!(
            provenance.region,
            RegionBinding::from_region(index.region()).required()
        );
        let Classification::Match(assessment) = classify(evidence, Some(adapted)) else {
            fixture_failure("production price did not join");
        };
        assert_eq!(assessment.decision, RemediationRecommended);
        assert_eq!(assessment.pricing, Pricing::Priced(adapted));
        let published = publication(evidence, Some(adapted)).required();
        assert_eq!(published.amount_minor, 250);
        assert_eq!(published.rate_provenance, provenance);
    }
}

#[test]
fn production_region_binding_rejects_foreign_valid_quote_then_recovers() {
    let us_east_1 = Region::parse("us-east-1").required();
    let us_west_2 = Region::parse("us-west-2").required();
    let east_index = offer_index_in_region("0.0000000025", &us_east_1);
    let east_evidence = observation_in_region(Duplicate, 77, &us_east_1);

    let east_quote = adapt_in_region(&east_evidence, &east_index, &us_east_1).required();
    let accepted = assess_batch(&[east_evidence], &[east_quote]).required();
    assert_eq!(
        accepted
            .items
            .get(0)
            .required()
            .publication()
            .required()
            .amount_minor,
        25
    );
    assert_eq!(
        adapt_in_region_query(&east_evidence, &east_index, &us_east_1, &us_west_2),
        Err(ProvenPriceError::RegionMismatch),
    );
    let west_index = offer_index_in_region("0.0000000025", &us_west_2);
    let mut west_evidence = east_evidence;
    west_evidence.region = RegionBinding::from_region(&us_west_2).required();
    let foreign_valid_quote = adapt_in_region(&west_evidence, &west_index, &us_west_2).required();

    let foreign_alone = assess_batch(&[west_evidence], &[foreign_valid_quote]).required();
    assert_eq!(
        foreign_alone
            .items
            .get(0)
            .required()
            .publication()
            .required()
            .amount_minor,
        25
    );
    let adverse = assess_batch(&[east_evidence], &[foreign_valid_quote]).required();
    let Item::Assessed(assessment) = &adverse.items.get(0).required() else {
        fixture_failure("cross-region quote should preserve the assessment");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::RegionMismatch));
    assert_eq!(assessment.decision, Decision::NotAssessed);
    assert_eq!(adverse.items.get(0).required().publication(), None);

    let recovered = assess_batch(&[east_evidence], &[east_quote]).required();
    assert_eq!(
        recovered
            .items
            .get(0)
            .required()
            .publication()
            .required()
            .amount_minor,
        25
    );
    assert_eq!(
        recovered
            .items
            .get(0)
            .required()
            .publication()
            .required()
            .rate_provenance
            .region(),
        east_evidence.region
    );
}

#[test]
fn real_consumer_rejects_forged_rate_then_recovers() {
    let evidence = observation(Duplicate, 77);
    let index = offer_index("0.0000000025");
    let valid = adapt(&evidence, &index).required();
    let accepted = assess_batch(&[evidence], &[valid]).required();
    let accepted_publication = accepted.items.get(0).required().publication().required();
    assert_eq!(accepted_publication.amount_minor, 25);
    assert_eq!(
        accepted_publication.rate_provenance,
        valid.rate_provenance.required()
    );

    let mut forged = valid;
    forged.rate_minor_per_scaled_hour = 26;
    forged.amount_minor = 26;
    let adverse = assess_batch(&[evidence], &[forged]).required();
    let Item::Assessed(assessment) = &adverse.items.get(0).required() else {
        fixture_failure("forged rate should remain an assessed item");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::RateMismatch));
    assert_eq!(assessment.decision, Decision::NotAssessed);
    assert_eq!(adverse.items.get(0).required().publication(), None);
    assert_eq!(publication(evidence, Some(forged)), None);

    let recovered = assess_batch(&[evidence], &[valid]).required();
    assert_eq!(recovered, accepted);
    assert_eq!(
        recovered
            .items
            .get(0)
            .required()
            .publication()
            .required()
            .amount_minor,
        25
    );
}

#[test]
fn stale_unverified_and_wrong_product_rates_are_typed_and_unpublishable() {
    let evidence = observation(Duplicate, 7);
    let index = offer_index("0.0000000025");
    let valid = adapt(&evidence, &index).required();

    let mut stale = valid;
    stale.rate_provenance.as_mut().required().effective_end = Some(RATE_DATE);
    assert_eq!(
        classify(evidence, Some(stale)),
        Classification::Match(Assessment {
            id: Duplicate,
            subject: 7,
            evidence,
            pricing: Pricing::Unpriced(U::StaleRate),
            decision: Decision::NotAssessed,
        })
    );
    assert_eq!(publication(evidence, Some(stale)), None);

    let mut unverified = valid;
    unverified.rate_provenance.as_mut().required().verification = RateVerification::Unverified;
    let Classification::Match(assessment) = classify(evidence, Some(unverified)) else {
        fixture_failure("unverified rate should match as unpriced");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::UnverifiedRate));
    assert_eq!(publication(evidence, Some(unverified)), None);

    let mut wrong_product = valid;
    wrong_product.rate_provenance.as_mut().required().product = PriceUnit::Other;
    let Classification::Match(assessment) = classify(evidence, Some(wrong_product)) else {
        fixture_failure("wrong product should match as unpriced");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::ProductMismatch));
    assert_eq!(publication(evidence, Some(wrong_product)), None);

    let mut wrong_currency = valid;
    wrong_currency.rate_provenance.as_mut().required().currency = *b"EUR";
    let Classification::Match(assessment) = classify(evidence, Some(wrong_currency)) else {
        fixture_failure("wrong currency should match as unpriced");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::CurrencyMismatch));
    assert_eq!(publication(evidence, Some(wrong_currency)), None);

    assert_eq!(
        adapt_with(
            &evidence,
            &index,
            "Other",
            "LoadBalancerUsage",
            Currency::USD,
            PriceInstant::midnight(PriceDate::new(2026, 12, 19).required())
        ),
        Err(ProvenPriceError::ProductMismatch)
    );
    assert_eq!(
        adapt_with(
            &evidence,
            &index,
            "AWSELB",
            "LoadBalancerUsage",
            Currency::EUR,
            PriceInstant::midnight(PriceDate::new(2026, 12, 19).required())
        ),
        Err(ProvenPriceError::CurrencyMismatch)
    );
    assert_eq!(
        adapt_with(
            &evidence,
            &index,
            "AWSELB",
            "LoadBalancerUsage",
            Currency::USD,
            PriceInstant::midnight(PriceDate::new(2026, 12, 20).required())
        ),
        Err(ProvenPriceError::StaleRate)
    );
    let wrong_offer = OFFER_TEMPLATE.replace("AWSELB", "Other");
    let wrong_index = ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").required(),
        wrong_offer.as_bytes(),
    )
    .required();
    assert_eq!(
        adapt(&evidence, &wrong_index),
        Err(ProvenPriceError::UnverifiedRate)
    );

    let future_offer = OFFER_TEMPLATE.replace("2026-01-01", "2027-01-01");
    let future_index = ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").required(),
        future_offer.as_bytes(),
    )
    .required();
    assert_eq!(
        adapt(&evidence, &future_index),
        Err(ProvenPriceError::StaleRate)
    );

    let region = Region::parse("us-east-1").required();
    let dimensions = [
        ("regionCode", region.as_str()),
        ("servicecode", "AWSELB"),
        ("usagetype", "LoadBalancerUsage"),
    ];
    assert_eq!(
        proven_price(
            &evidence,
            &index,
            RateQuery {
                region: &region,
                sku: "ELB",
                dimensions: &dimensions,
                term_type: "OnDemand",
                dimension_code: "ELB.MISSING.hourly",
                currency: Currency::USD,
                at: PriceInstant::midnight(PriceDate::new(2026, 12, 19).required()),
                tier: 0,
            },
        ),
        Err(ProvenPriceError::UnverifiedRate)
    );
}

#[test]
fn missing_negative_and_mismatched_quantities_cannot_create_savings() {
    let mut missing = observation(Duplicate, 7);
    missing.signal.as_mut().required().billable_quantity_scaled = None;
    assert_eq!(
        classify(missing, Some(price(Duplicate, 7))),
        Classification::Unknown(N::MissingQuantity)
    );
    let index = offer_index("0.0000000025");
    assert_eq!(
        adapt(&missing, &index),
        Err(ProvenPriceError::InvalidQuantity)
    );

    let mut negative = observation(Duplicate, 7);
    negative.signal.as_mut().required().billable_quantity_scaled = Some(-1);
    assert_eq!(
        classify(negative, Some(price(Duplicate, 7))),
        Classification::Unknown(N::InvalidSignal)
    );
    assert!(matches!(
        adapt(&negative, &index),
        Err(ProvenPriceError::Price(_))
    ));

    let evidence = observation(Duplicate, 7);
    let mismatched = Price {
        quantity_scaled: 2 * MONEY_SCALE,
        amount_minor: 50,
        ..price(Duplicate, 7)
    };
    let Classification::Match(assessment) = classify(evidence, Some(mismatched)) else {
        fixture_failure("quantity mismatch should remain an assessed, unpriced match");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::QuantityMismatch));
    assert_eq!(assessment.decision, Decision::NotAssessed);
    assert_eq!(assessment.remediation(), None);
}

#[test]
fn interval_dates_are_derived_and_full_coverage_is_required() {
    assert_eq!(
        interval_dates(&INTERVAL),
        Some((RATE_DATE, RateDate::new(2026, 12, 25)))
    );

    let evidence = observation(Duplicate, 7);
    let mut mislabeled = evidence;
    mislabeled.interval.as_mut().required().date = RateDate::new(2026, 12, 20);
    let mut mislabeled_price = price(Duplicate, 7);
    mislabeled_price.interval = mislabeled.interval.required();
    mislabeled_price
        .rate_provenance
        .as_mut()
        .required()
        .interval = mislabeled_price.interval;
    assert_eq!(
        classify(mislabeled, Some(mislabeled_price)),
        Classification::Match(Assessment {
            id: Duplicate,
            subject: 7,
            evidence: mislabeled,
            pricing: Pricing::Unpriced(U::IntervalMismatch),
            decision: Decision::NotAssessed,
        })
    );
    assert_eq!(publication(mislabeled, Some(mislabeled_price)), None);
    assert_eq!(
        adapt(&mislabeled, &offer_index("0.0000000025")),
        Err(ProvenPriceError::InvalidInterval)
    );

    let mut expires_before_interval_end = price(Duplicate, 7);
    expires_before_interval_end
        .rate_provenance
        .as_mut()
        .required()
        .effective_end = Some(RateDate::new(2026, 12, 20));
    let Classification::Match(assessment) = classify(evidence, Some(expires_before_interval_end))
    else {
        fixture_failure("expired rate should remain an assessed item");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::StaleRate));
    assert_eq!(assessment.decision, Decision::NotAssessed);
    assert_eq!(
        publication(evidence, Some(expires_before_interval_end)),
        None
    );

    let recovered = price(Duplicate, 7);
    let Classification::Match(recovered_assessment) = classify(evidence, Some(recovered)) else {
        fixture_failure("valid rate should recover after rejected interval and expiry cases");
    };
    assert_eq!(recovered_assessment.pricing, Pricing::Priced(recovered));
    assert!(publication(evidence, Some(recovered)).is_some());
    assert!(adapt(&evidence, &offer_index("0.0000000025")).is_ok());
}

#[test]
fn public_price_index_consumer_isolates_results_and_does_not_retain_prior_publication() {
    let region = Region::parse("us-east-1").required();
    let index = offer_index_in_region("0.0000000025", &region);
    let valid = observation_in_region(Duplicate, 91, &region);
    let valid_report = catalog_report(&[valid], &index);
    assert_eq!(valid_report.recommended_savings_minor, 25);
    assert_eq!(valid_report.items.len(), 1);
    assert_eq!(
        valid_report
            .items
            .get(0)
            .required()
            .publication()
            .required()
            .amount_minor,
        25
    );

    // Reuse the duplicate's local subject ID: the consumer must reject listener
    // pricing rather than leak the valid load-balancer quote across policy IDs.
    let listener = observation_in_region(Listener, 91, &region);
    assert_eq!(
        adapt(&listener, &index),
        Err(ProvenPriceError::NoAvoidableCharge)
    );
    let listener_report = catalog_report(&[listener], &index);
    assert_eq!(listener_report.recommended_savings_minor, 0);
    assert_eq!(listener_report.items.len(), 1);
    assert_eq!(listener_report.items.get(0).required().id(), Listener);
    let Item::Assessed(assessment) = &listener_report.items.get(0).required() else {
        fixture_failure("complete listener evidence should be an assessed unpriced item");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::NoAvoidableCharge));
    assert_eq!(assessment.decision, Decision::NotAssessed);
    assert_eq!(listener_report.items.get(0).required().publication(), None);

    let mut missing_interval = valid;
    missing_interval.interval = None;
    let rejected_after_listener = catalog_report(&[listener, missing_interval], &index);
    assert_eq!(rejected_after_listener.recommended_savings_minor, 0);
    assert_eq!(rejected_after_listener.items.len(), 2);
    assert!(
        rejected_after_listener
            .items
            .iter()
            .all(|item| item.publication().is_none())
    );
    assert!(rejected_after_listener.items.iter().any(|item| matches!(
        item,
        Item::Unknown { id, reason: N::MissingInterval, .. } if *id == Duplicate
    )));
    let rejected = catalog_report(&[missing_interval], &index);
    assert_eq!(rejected.recommended_savings_minor, 0);
    assert_eq!(rejected.items.len(), 1);
    assert!(matches!(
        rejected.items.get(0).required(),
        Item::Unknown {
            reason: N::MissingInterval,
            ..
        }
    ));
    assert_eq!(rejected.items.get(0).required().publication(), None);
    assert_eq!(
        catalog_report(&[valid], &index),
        valid_report,
        "the duplicate price must be independently resolved after listener rejection"
    );

    let mut active = valid;
    active.signal.as_mut().required().active_counterexample = true;
    let rejected_active = catalog_report(&[active], &index);
    assert!(rejected_active.items.is_empty());
    assert_eq!(rejected_active.recommended_savings_minor, 0);
}

#[test]
fn region_price_catalog_rejects_mismatch_and_recovers_in_public_consumer() {
    let west = Region::parse("us-west-2").required();
    let east = Region::parse("us-east-1").required();
    let east_index = offer_index_in_region("0.0000000025", &east);
    let west_evidence = observation_in_region(Duplicate, 93, &west);
    let mismatch = catalog_report(&[west_evidence], &east_index);
    assert_eq!(mismatch.recommended_savings_minor, 0);
    assert_eq!(mismatch.items.len(), 1);
    let Item::Assessed(assessment) = &mismatch.items.get(0).required() else {
        fixture_failure("complete mismatched-region evidence remains an assessed item");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::RegionMismatch));
    assert_eq!(assessment.decision, Decision::NotAssessed);
    assert_eq!(mismatch.items.get(0).required().publication(), None);

    let west_index = offer_index_in_region("0.0000000025", &west);
    let recovered = catalog_report(&[west_evidence], &west_index);
    assert_eq!(recovered.recommended_savings_minor, 25);
    assert_eq!(recovered.items.len(), 1);
    assert_eq!(recovered.items.get(0).required().id(), Duplicate);
    assert_eq!(
        recovered
            .items
            .get(0)
            .required()
            .publication()
            .required()
            .amount_minor,
        25
    );
}

#[test]
fn exact_thresholds_duplicates_and_protection_hold_at_report_boundary() {
    let region = Region::parse("us-east-1").required();
    let index = offer_index_in_region("0.0000000025", &region);

    let mut below = observation_in_region(Duplicate, 94, &region);
    below.signal.as_mut().required().count = 0;
    let below_report = catalog_report(&[below], &index);
    assert!(below_report.items.is_empty());

    let listener_at = observation_in_region(Listener, 98, &region);
    let listener_at_report = catalog_report(&[listener_at], &index);
    assert_eq!(listener_at_report.items.len(), 1);
    assert_eq!(listener_at_report.items.get(0).required().id(), Listener);
    assert!(matches!(
        listener_at_report.items.get(0).required(),
        Item::Assessed(Assessment {
            pricing: Pricing::Unpriced(U::NoAvoidableCharge),
            ..
        })
    ));
    let mut listener_above = listener_at;
    listener_above.signal.as_mut().required().count = 1;
    assert!(catalog_report(&[listener_above], &index).items.is_empty());

    let at = observation_in_region(Duplicate, 95, &region);
    let at_report = catalog_report(&[at], &index);
    assert_eq!(at_report.items.len(), 1);
    assert_eq!(at_report.items.get(0).required().amount_minor(), Some(25));
    let mut above = at;
    above.signal.as_mut().required().count = 2;
    let above_report = catalog_report(&[above], &index);
    assert_eq!(above_report.items.len(), 1);
    assert_eq!(
        above_report.items.get(0).required().amount_minor(),
        Some(25)
    );
    let report = catalog_report(&[at, at, at], &index);
    assert_eq!(report.items.len(), 1);
    assert_eq!(report.items.get(0).required().id(), Duplicate);
    assert_eq!(report.items.get(0).required().subject(), &95);
    assert_eq!(report.items.get(0).required().amount_minor(), Some(25));
    assert_eq!(report.recommended_savings_minor, 25);
    assert_eq!(
        report
            .items
            .get(0)
            .required()
            .publication()
            .required()
            .amount_minor,
        25
    );

    let mut protected = observation_in_region(Duplicate, 96, &region);
    protected.protection = Prot::Protected;
    let protected_report = catalog_report(&[protected], &index);
    assert_eq!(protected_report.recommended_savings_minor, 0);
    assert_eq!(protected_report.items.len(), 1);
    let Item::Assessed(assessment) = &protected_report.items.get(0).required() else {
        fixture_failure("protected matching evidence must remain assessed");
    };
    assert_eq!(assessment.decision, Decision::Protected);
    assert_eq!(protected_report.items.get(0).required().publication(), None);

    let mut retention = observation_in_region(Duplicate, 97, &region);
    retention.protection = Prot::RetentionLocked;
    let retention_report = catalog_report(&[retention], &index);
    assert_eq!(retention_report.recommended_savings_minor, 0);
    assert_eq!(retention_report.items.len(), 1);
    let Item::Assessed(assessment) = &retention_report.items.get(0).required() else {
        fixture_failure("retention-locked matching evidence must remain assessed");
    };
    assert_eq!(assessment.decision, Decision::RetentionBlocked);
    assert_eq!(retention_report.items.get(0).required().publication(), None);
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config {
        cases: 24,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_0505),
        ..proptest::test_runner::Config::default()
    })]

    #[test]
    fn public_consumer_preserves_each_balancing_policy_identity(
        id in proptest::prop_oneof![
            proptest::strategy::Just(Listener),
            proptest::strategy::Just(Duplicate)
        ],
        subject in proptest::prelude::any::<u64>(),
        quantity in 1i128..=4i128,
    ) {
        let region = Region::parse("us-east-1").required();
        let index = offer_index_in_region("0.0000000025", &region);
        let mut evidence = observation_in_region(id, subject, &region);
        evidence.signal.as_mut().required().billable_quantity_scaled =
            Some(quantity * MONEY_SCALE);

        let report = catalog_report(&[evidence], &index);
        proptest::prop_assert_eq!(report.items.len(), 1);
        proptest::prop_assert_eq!(report.items.get(0).required().id(), id);
        proptest::prop_assert_eq!(report.items.get(0).required().subject(), &subject);
        proptest::prop_assert_eq!(report.items.get(0).required().region(), evidence.region);
        let assessment = match &report.items.get(0).required() {
            Item::Assessed(assessment) => assessment,
            _ => return Err(proptest::test_runner::TestCaseError::fail(
                "eligible evidence must remain an assessed policy result",
            )),
        };
        proptest::prop_assert_eq!(assessment.evidence.id, id);
        proptest::prop_assert_eq!(assessment.evidence.subject, subject);
        proptest::prop_assert_eq!(assessment.evidence.signal.required().billable_quantity_scaled,
                        Some(quantity * MONEY_SCALE));

        match id {
            Listener => {
                proptest::prop_assert_eq!(assessment.pricing,
                                Pricing::Unpriced(U::NoAvoidableCharge));
                proptest::prop_assert_eq!(assessment.decision, Decision::NotAssessed);
                proptest::prop_assert_eq!(report.recommended_savings_minor, 0);
                proptest::prop_assert_eq!(report.items.get(0).required().publication(), None);
            }
            Duplicate => {
                let expected_minor = quantity * 25;
                proptest::prop_assert_eq!(report.items.get(0).required().amount_minor(), Some(expected_minor));
                proptest::prop_assert_eq!(report.recommended_savings_minor, expected_minor);
                proptest::prop_assert_eq!(report.items.get(0).required().publication().required().amount_minor,
                                expected_minor);
            }
        }
    }
}

#[test]
fn listener_reference_counts_never_publish_an_unsupported_charge() {
    let evidence = observation(Listener, 7);
    let listener_price = price(Listener, 7);
    let Classification::Match(assessment) = classify(evidence, Some(listener_price)) else {
        fixture_failure("listener evidence should match");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::NoAvoidableCharge));
    assert_eq!(assessment.decision, Decision::NotAssessed);
    assert_eq!(assessment.remediation(), None);
    assert_eq!(publication(evidence, Some(listener_price)), None);
    assert_eq!(
        adapt(&evidence, &offer_index("0.0000000025")),
        Err(ProvenPriceError::NoAvoidableCharge)
    );
}
