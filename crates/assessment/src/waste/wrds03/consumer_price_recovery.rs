use super::*;

#[test]
fn proxy_resolved_offer_rejects_wrong_finding_then_recovers() {
    let input = valid_input(CheckId::OverprovisionedProxyCapacity, "proxy-priced");
    let other = valid_input(CheckId::OverprovisionedProxyCapacity, "proxy-other");
    with_view(&[input.clone(), other], |view| {
        let finding = view
            .findings()
            .find(|finding| finding.resource() == &input.binding.resource)
            .expect("authoritative proxy finding");
        let wrong_finding = view
            .findings()
            .find(|item_finding| item_finding.resource() != &input.binding.resource)
            .expect("other proxy finding");
        let index = offer_index(
            CheckId::OverprovisionedProxyCapacity,
            expected_component_cost(input.check),
        )
        .expect("valid proxy offer fixture");
        let region = finding.resource().region.clone();
        let dimensions = [
            ("regionCode", region.as_str()),
            ("servicecode", "AmazonRDS"),
        ];
        let candidates = [RateCandidate {
            sku: "RDS-SKU",
            dimension_code: "RDS-SKU.TERM.hourly",
        }];
        let quote = price_item_quantity(
            &index,
            ItemRateQuery {
                partition: Partition::Aws,
                region: &region,
                service_code: "AmazonRDS",
                dimensions: &dimensions,
                candidates: &candidates,
                term_attributes: &[],
                applicable_to: &[],
                term_type: "OnDemand",
                currency: Currency::USD,
                at: PriceInstant::parse("2024-12-01T00:00:00Z").expect("price instant"),
                tier: 0,
            },
            UsageQuantity::new(
                Unit::Hours,
                DecimalScaled::parse("720").expect("monthly usage"),
            )
            .expect("valid usage"),
        )
        .expect("resolved production price quote");
        assert_eq!(
            input
                .clone()
                .with_proxy_item_price(&quote, &wrong_finding)
                .err(),
            Some(RdsPricingError::InvalidFinding)
        );
        let bound = input
            .clone()
            .with_proxy_item_price(&quote, &finding)
            .expect("exact finding recovers from rejected binding");
        assert_eq!(bound.cost.usd_micros_per_month, Some(18));
        let assessment = assess_rds(view, &[bound]);
        assert_eq!(assessment.publication().len(), 1);
        assert_eq!(
            assessment.items()[0].priced_monthly_savings_micros(),
            Some(270)
        );
    });
}

#[test]
fn fractional_micro_month_price_is_priced_and_truncates_after_excess_product() {
    let input = valid_input(CheckId::OverprovisionedProxyCapacity, "proxy-sub-micro");
    with_view(&[input.clone()], |view| {
        let finding = view
            .findings()
            .find(|finding| finding.resource() == &input.binding.resource)
            .expect("authoritative proxy finding");
        let index = offer_index_for_hourly_units(CheckId::OverprovisionedProxyCapacity, 140_001)
            .expect("fractional scaled offer fixture");
        let region = finding.resource().region.clone();
        let dimensions = [
            ("regionCode", region.as_str()),
            ("servicecode", "AmazonRDS"),
        ];
        let candidates = [RateCandidate {
            sku: "RDS-SKU",
            dimension_code: "RDS-SKU.TERM.hourly",
        }];
        let quote = price_item_quantity(
            &index,
            ItemRateQuery {
                partition: Partition::Aws,
                region: &region,
                service_code: "AmazonRDS",
                dimensions: &dimensions,
                candidates: &candidates,
                term_attributes: &[],
                applicable_to: &[],
                term_type: "OnDemand",
                currency: Currency::USD,
                at: PriceInstant::parse("2024-12-01T00:00:00Z").expect("price instant"),
                tier: 0,
            },
            UsageQuantity::new(
                Unit::Hours,
                DecimalScaled::parse("720").expect("monthly usage"),
            )
            .expect("valid usage"),
        )
        .expect("resolved fractional production price quote");
        assert_eq!(quote.priced().amount().scaled_units(), 100_800_720);
        let bound = input
            .clone()
            .with_proxy_item_price(&quote, &finding)
            .expect("sub-micro monthly cost is priced");
        assert_eq!(bound.cost.usd_micros_per_month, Some(10_080));
        assert_eq!(bound.cost.scaled_units_per_month, Some(100_800_720));
        let assessment = assess_rds(view, &[bound]);
        assert_eq!(assessment.publication().len(), 1);
        assert_eq!(
            assessment.items()[0].priced_monthly_savings_micros(),
            Some(151_201)
        );
    });
}

#[test]
fn aurora_instance_offer_cannot_publish_cluster_month_savings() {
    let input = valid_input(CheckId::IdleAuroraCluster, "aurora-priced");
    let other = valid_input(CheckId::IdleAuroraCluster, "aurora-other");
    with_view(&[input.clone(), other], |view| {
        let finding = view
            .findings()
            .find(|finding| finding.resource() == &input.binding.resource)
            .expect("authoritative Aurora finding");
        let wrong_finding = view
            .findings()
            .find(|item_finding| item_finding.resource() != &input.binding.resource)
            .expect("other Aurora finding");
        let index = offer_index(
            CheckId::IdleAuroraCluster,
            expected_component_cost(input.check),
        )
        .expect("valid Aurora offer fixture");
        let query = ManagedDbQuery {
            engine: DatabaseEngine::AuroraMySql,
            deployment: Deployment::Aurora,
            region: &finding.resource().region,
            sku: "RDS-SKU",
            dimension_code: "RDS-SKU.TERM.hourly",
            cores: 2,
            support_start_seconds: 0,
            support_end_seconds: 2_592_000,
            currency: Currency::USD,
            at: PriceInstant::parse("2024-12-01T00:00:00Z").expect("price instant"),
        };
        let quote = price_managed_db(&index, query).expect("resolved managed database price");
        assert_eq!(quote.hour_basis(), crate::prices::p07::HourBasis::Instance);
        assert_eq!(
            input
                .clone()
                .with_managed_db_price(&quote, &wrong_finding)
                .err(),
            Some(RdsPricingError::InvalidFinding)
        );
        assert_eq!(
            input.clone().with_managed_db_price(&quote, &finding).err(),
            Some(RdsPricingError::IncompleteClusterPricingScope)
        );
        let assessment = assess_rds(view, &[input]);
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.items()[0].priced_monthly_savings_micros(), None);
        assert_eq!(
            assessment.items()[0].unpriced_reason(),
            Some(NotAssessedReason::IncompleteClusterPricingScope)
        );
    });
}
