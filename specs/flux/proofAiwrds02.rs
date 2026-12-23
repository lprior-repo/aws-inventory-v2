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

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[2, 0]))]
    fn reader_missing_billed_quantity_is_not_assessed() -> decision::Classification {
        decision::classify(
            decision::CheckId::IdleReader,
            decision::RdsEvidence {
                billed_reader_hours_scaled: None,
                billed_resource_digest: Some([7; 32]),
                ..reader_pricing_evidence()
            },
            decision::MonthlyRate {
                usd_micros_per_month: Some(250),
            },
            100,
        )
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[2, 0]))]
    fn reader_negative_billed_quantity_is_not_assessed() -> decision::Classification {
        decision::classify(
            decision::CheckId::IdleReader,
            decision::RdsEvidence {
                billed_reader_hours_scaled: Some(-1),
                ..reader_pricing_evidence()
            },
            decision::MonthlyRate {
                usd_micros_per_month: Some(250),
            },
            100,
        )
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[2, 0]))]
    fn reader_mismatched_billed_digest_is_not_assessed() -> decision::Classification {
        decision::classify(
            decision::CheckId::IdleReader,
            decision::RdsEvidence {
                billed_reader_hours_scaled: Some(1),
                billed_resource_digest: Some([11; 32]),
                ..reader_pricing_evidence()
            },
            decision::MonthlyRate {
                usd_micros_per_month: Some(250),
            },
            0,
        )
    }

    #[cfg_attr(flux, flux::sig(fn() -> Result<i128, decision::NotAssessedReason>[Err(decision::NotAssessedReason::MissingBilledQuantity)]))]
    fn missing_billed_quantity_never_reaches_pricing() -> Result<i128, decision::NotAssessedReason>
    {
        decision::billed_hours_for_pricing(
            decision::RdsEvidence {
                billed_reader_hours_scaled: None,
                ..reader_pricing_evidence()
            },
            [7; 32],
        )
    }

    #[cfg_attr(flux, flux::sig(fn() -> Result<i128, decision::NotAssessedReason>[Err(decision::NotAssessedReason::InvalidQuantity)]))]
    fn negative_billed_quantity_never_reaches_pricing() -> Result<i128, decision::NotAssessedReason>
    {
        decision::billed_hours_for_pricing(
            decision::RdsEvidence {
                billed_reader_hours_scaled: Some(-1),
                ..reader_pricing_evidence()
            },
            [7; 32],
        )
    }

    #[cfg_attr(flux, flux::sig(fn() -> Result<i128, decision::NotAssessedReason>[Err(decision::NotAssessedReason::MissingBilledQuantity)]))]
    fn mismatched_billed_identity_never_reaches_pricing()
    -> Result<i128, decision::NotAssessedReason> {
        decision::billed_hours_for_pricing(
            decision::RdsEvidence {
                billed_resource_digest: Some([11; 32]),
                ..reader_pricing_evidence()
            },
            [7; 32],
        )
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[0, 250]))]
    fn half_billed_quantity_is_classified_using_the_supplied_quote() -> decision::Classification {
        decision::classify(
            decision::CheckId::IdleReader,
            decision::RdsEvidence {
                billed_reader_hours_scaled: Some(3_650_000_000_000),
                ..reader_pricing_evidence()
            },
            decision::MonthlyRate {
                usd_micros_per_month: Some(250),
            },
            100,
        )
    }

    #[cfg_attr(flux, flux::sig(fn() -> Result<i128, decision::NotAssessedReason>[Ok(3_650_000_000_000)]))]
    fn half_billed_quantity_reaches_pricing_unchanged() -> Result<i128, decision::NotAssessedReason>
    {
        decision::billed_hours_for_pricing(
            decision::RdsEvidence {
                billed_reader_hours_scaled: Some(3_650_000_000_000),
                ..reader_pricing_evidence()
            },
            [7; 32],
        )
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
