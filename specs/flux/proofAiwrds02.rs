#[path = "../../crates/assessment/src/waste/wrds02/decision.rs"]
pub mod decision;

mod contracts {
    use crate::decision;

    #[cfg_attr(flux, flux::sig(fn(savings: i128[@s], threshold: i128[@t]) -> decision::Classification[if s > 0 && s >= t { 0 } else { 1 }, s]))]
    fn threshold_contract(savings: i128, threshold: i128) -> decision::Classification {
        decision::threshold_classification(savings, threshold)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[0, 100]))]
    fn exact_threshold_is_priced() -> decision::Classification {
        threshold_contract(100, 100)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[1, 99]))]
    fn one_below_threshold_is_unpriced() -> decision::Classification {
        threshold_contract(99, 100)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[1, 0]))]
    fn zero_is_not_a_savings_claim() -> decision::Classification {
        threshold_contract(0, 0)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[1, -1]))]
    fn negative_delta_is_not_a_savings_claim() -> decision::Classification {
        threshold_contract(-1, -1)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::NotAssessedReason[2]))]
    fn missing_billed_quantity_is_rejected_before_pricing() -> decision::NotAssessedReason {
        match decision::billed_hours_for_pricing(
            decision::RdsEvidence {
                billed_reader_hours_scaled: None,
                ..reader_pricing_evidence()
            },
            [7; 32],
        ) {
            Err(reason) => reason,
            Ok(_) => decision::NotAssessedReason::InvalidQuantity,
        }
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::NotAssessedReason[4]))]
    fn negative_billed_quantity_is_rejected_before_pricing() -> decision::NotAssessedReason {
        match decision::billed_hours_for_pricing(
            decision::RdsEvidence {
                billed_reader_hours_scaled: Some(-1),
                ..reader_pricing_evidence()
            },
            [7; 32],
        ) {
            Err(reason) => reason,
            Ok(_) => decision::NotAssessedReason::MissingBilledQuantity,
        }
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::NotAssessedReason[2]))]
    fn mismatched_billed_identity_is_rejected_before_pricing() -> decision::NotAssessedReason {
        match decision::billed_hours_for_pricing(
            decision::RdsEvidence {
                billed_resource_digest: Some([11; 32]),
                ..reader_pricing_evidence()
            },
            [7; 32],
        ) {
            Err(reason) => reason,
            Ok(_) => decision::NotAssessedReason::InvalidQuantity,
        }
    }

    #[cfg_attr(flux, flux::sig(fn() -> i128[3_650_000_000_000]))]
    fn full_billed_quantity_reaches_pricing_unchanged() -> i128 {
        match decision::billed_hours_for_pricing(
            decision::RdsEvidence {
                billed_reader_hours_scaled: Some(3_650_000_000_000),
                ..reader_pricing_evidence()
            },
            [7; 32],
        ) {
            Ok(hours) => hours,
            Err(_) => 0,
        }
    }

    #[cfg_attr(flux, flux::sig(fn() -> i128[365_000_000]))]
    fn full_quantity_chain_resolves_production_monthly_rate() -> i128 {
        let priced = 3_650_000_000_000i128 * 10_000_000_000i128 / 10_000_000_000i128;
        match decision::monthly_rate_from_scaled_amount(priced) {
            Some(micros) => micros,
            None => 0,
        }
    }

    #[cfg_attr(flux, flux::sig(fn() -> i128[182_500_000]))]
    fn half_quantity_chain_resolves_production_monthly_rate() -> i128 {
        let priced = 1_825_000_000_000i128 * 10_000_000_000i128 / 10_000_000_000i128;
        match decision::monthly_rate_from_scaled_amount(priced) {
            Some(micros) => micros,
            None => 0,
        }
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[0, 365_000_000]))]
    fn full_quantity_classifies_priced_at_production_rate() -> decision::Classification {
        threshold_contract(365_000_000, 100)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[0, 182_500_000]))]
    fn half_quantity_classifies_priced_at_production_rate() -> decision::Classification {
        threshold_contract(182_500_000, 100)
    }

    fn reader_pricing_evidence() -> decision::RdsEvidence {
        decision::RdsEvidence {
            kind: decision::ResourceKind::ReaderInstance,
            connections_in_window: Some(0),
            connection_metrics_complete: Some(true),
            billed_reader_hours_scaled: Some(7_300_000_000_000),
            billed_resource_digest: Some([7; 32]),
            backend_connections_in_window: None,
            is_reader: Some(true),
            no_failover_duty: Some(true),
            no_read_capacity_duty: Some(true),
            lookback_hours: Some(720),
            target_references_complete: None,
            consumer_scope_complete: None,
            has_registered_consumer: None,
            has_latent_consumer: None,
            has_dr_consumer: None,
            owner_confirmed_no_consumer: None,
            protection: None,
            deployed_resource_digest: Some([7; 32]),
            price_identity_digest: None,
            proxy_class_digest: None,
        }
    }
}
