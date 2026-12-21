const OFFER_TEMPLATE: &str = r#"{"formatVersion":"v1.0","publicationDate":"2026-12-19T00:00:00Z","products":{"ELB":{"sku":"ELB","attributes":{"regionCode":"us-east-1","servicecode":"AWSELB","usagetype":"LoadBalancerUsage"}}},"terms":{"OnDemand":{"ELB":{"ELB.VALID":{"sku":"ELB","offerTermCode":"VALID","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"ELB.VALID.hourly":{"rateCode":"ELB.VALID.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0000000025"}}}}}}}}"#;

fn observation_in_region(id: CheckId, subject: u64, region: &Region) -> Observation<u64> {
    let mut evidence = observation(id, subject);
    evidence.region = RegionBinding::from_region(region).unwrap();
    evidence
}

fn offer_index(rate: &str) -> crate::prices::p02::PriceIndex {
    offer_index_in_region(rate, &Region::parse("us-east-1").unwrap())
}

fn offer_index_in_region(rate: &str, region: &Region) -> crate::prices::p02::PriceIndex {
    let source = OFFER_TEMPLATE
        .replace("us-east-1", region.as_str())
        .replace("0.0000000025", rate);
    ingest_offer_file(Partition::Aws, region.clone(), source.as_bytes())
        .expect("valid AWS offer fixture")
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
            at: PriceInstant::midnight(PriceDate::new(2026, 12, 19).unwrap()),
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
    let region = Region::parse("us-east-1").unwrap();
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
        PriceInstant::midnight(PriceDate::new(2026, 12, 19).unwrap()),
    )
}

#[test]
fn production_pricing_adapter_binds_real_offer_product_date_currency_and_amount() {
    for id in CheckId::ALL {
        let mut evidence = observation(id, 77);
        evidence.signal.as_mut().unwrap().billable_quantity_scaled = Some(10 * MONEY_SCALE);
        let index = offer_index("0.0000000025");
        if id == Listener {
            assert_eq!(
                adapt(&evidence, &index),
                Err(ProvenPriceError::NoAvoidableCharge)
            );
            continue;
        }
        let adapted = adapt(&evidence, &index).unwrap();
        let provenance = adapted.rate_provenance.unwrap();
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
            RegionBinding::from_region(index.region()).unwrap()
        );
        let Classification::Match(assessment) = classify(evidence, Some(adapted)) else {
            panic!("production price did not join");
        };
        assert_eq!(assessment.decision, RemediationRecommended);
        assert_eq!(assessment.pricing, Pricing::Priced(adapted));
        let published = publication(evidence, Some(adapted)).unwrap();
        assert_eq!(published.amount_minor, 250);
        assert_eq!(published.rate_provenance, provenance);
    }
}

#[test]
fn production_region_binding_rejects_foreign_valid_quote_then_recovers() {
    let us_east_1 = Region::parse("us-east-1").unwrap();
    let us_west_2 = Region::parse("us-west-2").unwrap();
    let east_index = offer_index_in_region("0.0000000025", &us_east_1);
    let east_evidence = observation_in_region(Duplicate, 77, &us_east_1);

    let east_quote = adapt_in_region(&east_evidence, &east_index, &us_east_1)
        .expect("real indexed quote for the deployed region");
    let accepted = assess_batch(&[east_evidence], &[east_quote]).unwrap();
    assert_eq!(accepted.items[0].publication().unwrap().amount_minor, 25);
    assert_eq!(
        adapt_in_region_query(&east_evidence, &east_index, &us_east_1, &us_west_2),
        Err(ProvenPriceError::RegionMismatch),
    );
    let west_index = offer_index_in_region("0.0000000025", &us_west_2);
    let mut west_evidence = east_evidence;
    west_evidence.region = RegionBinding::from_region(&us_west_2).unwrap();
    let foreign_valid_quote = adapt_in_region(&west_evidence, &west_index, &us_west_2)
        .expect("real indexed quote differing only by deployed region");

    let foreign_alone = assess_batch(&[west_evidence], &[foreign_valid_quote]).unwrap();
    assert_eq!(
        foreign_alone.items[0].publication().unwrap().amount_minor,
        25
    );
    let adverse = assess_batch(&[east_evidence], &[foreign_valid_quote]).unwrap();
    let Item::Assessed(assessment) = &adverse.items[0] else {
        panic!("cross-region quote should preserve the assessment");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::RegionMismatch));
    assert_eq!(assessment.decision, Decision::NotAssessed);
    assert_eq!(adverse.items[0].publication(), None);

    let recovered = assess_batch(&[east_evidence], &[east_quote]).unwrap();
    assert_eq!(recovered.items[0].publication().unwrap().amount_minor, 25);
    assert_eq!(
        recovered.items[0]
            .publication()
            .unwrap()
            .rate_provenance
            .region(),
        east_evidence.region
    );
}

#[test]
fn real_consumer_rejects_forged_rate_then_recovers() {
    let evidence = observation(Duplicate, 77);
    let index = offer_index("0.0000000025");
    let valid = adapt(&evidence, &index).unwrap();
    let accepted = assess_batch(&[evidence], &[valid]).unwrap();
    let accepted_publication = accepted.items[0].publication().unwrap();
    assert_eq!(accepted_publication.amount_minor, 25);
    assert_eq!(
        accepted_publication.rate_provenance,
        valid.rate_provenance.unwrap()
    );

    let mut forged = valid;
    forged.rate_minor_per_scaled_hour = 26;
    forged.amount_minor = 26;
    let adverse = assess_batch(&[evidence], &[forged]).unwrap();
    let Item::Assessed(assessment) = &adverse.items[0] else {
        panic!("forged rate should remain an assessed item");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::RateMismatch));
    assert_eq!(assessment.decision, Decision::NotAssessed);
    assert_eq!(adverse.items[0].publication(), None);
    assert_eq!(publication(evidence, Some(forged)), None);

    let recovered = assess_batch(&[evidence], &[valid]).unwrap();
    assert_eq!(recovered, accepted);
    assert_eq!(recovered.items[0].publication().unwrap().amount_minor, 25);
}

#[test]
fn stale_unverified_and_wrong_product_rates_are_typed_and_unpublishable() {
    let evidence = observation(Duplicate, 7);
    let index = offer_index("0.0000000025");
    let valid = adapt(&evidence, &index).unwrap();

    let mut stale = valid;
    stale.rate_provenance.as_mut().unwrap().effective_end = Some(RATE_DATE);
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
    unverified.rate_provenance.as_mut().unwrap().verification = RateVerification::Unverified;
    let Classification::Match(assessment) = classify(evidence, Some(unverified)) else {
        panic!("unverified rate should match as unpriced");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::UnverifiedRate));
    assert_eq!(publication(evidence, Some(unverified)), None);

    let mut wrong_product = valid;
    wrong_product.rate_provenance.as_mut().unwrap().product = PriceUnit::Other;
    let Classification::Match(assessment) = classify(evidence, Some(wrong_product)) else {
        panic!("wrong product should match as unpriced");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::ProductMismatch));
    assert_eq!(publication(evidence, Some(wrong_product)), None);

    let mut wrong_currency = valid;
    wrong_currency.rate_provenance.as_mut().unwrap().currency = *b"EUR";
    let Classification::Match(assessment) = classify(evidence, Some(wrong_currency)) else {
        panic!("wrong currency should match as unpriced");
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
            PriceInstant::midnight(PriceDate::new(2026, 12, 19).unwrap())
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
            PriceInstant::midnight(PriceDate::new(2026, 12, 19).unwrap())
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
            PriceInstant::midnight(PriceDate::new(2026, 12, 20).unwrap())
        ),
        Err(ProvenPriceError::StaleRate)
    );
    let wrong_offer = OFFER_TEMPLATE.replace("AWSELB", "Other");
    let wrong_index = ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").unwrap(),
        wrong_offer.as_bytes(),
    )
    .unwrap();
    assert_eq!(
        adapt(&evidence, &wrong_index),
        Err(ProvenPriceError::UnverifiedRate)
    );

    let future_offer = OFFER_TEMPLATE.replace("2026-01-01", "2027-01-01");
    let future_index = ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").unwrap(),
        future_offer.as_bytes(),
    )
    .unwrap();
    assert_eq!(
        adapt(&evidence, &future_index),
        Err(ProvenPriceError::StaleRate)
    );

    let region = Region::parse("us-east-1").unwrap();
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
                at: PriceInstant::midnight(PriceDate::new(2026, 12, 19).unwrap()),
                tier: 0,
            },
        ),
        Err(ProvenPriceError::UnverifiedRate)
    );
}

#[test]
fn missing_negative_and_mismatched_quantities_cannot_create_savings() {
    let mut missing = observation(Duplicate, 7);
    missing.signal.as_mut().unwrap().billable_quantity_scaled = None;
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
    negative.signal.as_mut().unwrap().billable_quantity_scaled = Some(-1);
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
        panic!("quantity mismatch should remain an assessed, unpriced match");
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
    mislabeled.interval.as_mut().unwrap().date = RateDate::new(2026, 12, 20);
    let mut mislabeled_price = price(Duplicate, 7);
    mislabeled_price.interval = mislabeled.interval.unwrap();
    mislabeled_price.rate_provenance.as_mut().unwrap().interval = mislabeled_price.interval;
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
        .unwrap()
        .effective_end = Some(RateDate::new(2026, 12, 20));
    let Classification::Match(assessment) = classify(evidence, Some(expires_before_interval_end))
    else {
        panic!("expired rate should remain an assessed item");
    };
    assert_eq!(assessment.pricing, Pricing::Unpriced(U::StaleRate));
    assert_eq!(assessment.decision, Decision::NotAssessed);
    assert_eq!(
        publication(evidence, Some(expires_before_interval_end)),
        None
    );

    let recovered = price(Duplicate, 7);
    let Classification::Match(recovered_assessment) = classify(evidence, Some(recovered)) else {
        panic!("valid rate should recover after rejected interval and expiry cases");
    };
    assert_eq!(recovered_assessment.pricing, Pricing::Priced(recovered));
    assert!(publication(evidence, Some(recovered)).is_some());
    assert!(adapt(&evidence, &offer_index("0.0000000025")).is_ok());
}

#[test]
fn listener_reference_counts_never_publish_an_unsupported_charge() {
    let evidence = observation(Listener, 7);
    let listener_price = price(Listener, 7);
    let Classification::Match(assessment) = classify(evidence, Some(listener_price)) else {
        panic!("listener evidence should match");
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
