use super::*;
use crate::prices::p01::Currency;
use crate::prices::p02::{PriceInstant, ingest_offer_file};
use crate::prices::rate::{RateQuery, resolve_rate};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::json;

fn classify(check: CheckId, evidence: &Evidence) -> Outcome {
    let region = Region::parse("us-east-1").expect("valid fixture region");
    super::classify(check, evidence, &region)
}

const STOPPED: CheckId = CheckId::StoppedInstanceRetention;
const UNCLAIMED: CheckId = CheckId::UnclaimedKubernetesDisk;

fn monthly_rate(
    currency: &str,
    amount: &str,
    term_type: &str,
    unit: &str,
) -> Option<MonthlyRateEvidence> {
    monthly_rate_for_offer(
        currency,
        amount,
        term_type,
        unit,
        "WEB-S05",
        "WEB-S05",
        "Storage",
        "AmazonEC2",
        "gp3",
        "gp3",
        Some("EBS:VolumeUsage.gp3"),
    )
}

fn monthly_rate_for_offer(
    currency: &str,
    amount: &str,
    term_type: &str,
    unit: &str,
    sku: &str,
    expected_sku: &str,
    product_family: &str,
    servicecode: &str,
    volume_api_name: &str,
    expected_volume_api_name: &str,
    usage_type: Option<&str>,
) -> Option<MonthlyRateEvidence> {
    let region = Region::parse("us-east-1").ok()?;
    let mut offer = json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-01-15T00:00:00Z",
        "products": {(sku): {"sku": sku, "productFamily": product_family, "attributes": {"regionCode": "us-east-1", "servicecode": servicecode, "volumeApiName": volume_api_name}}},
        "terms": {"OnDemand": {(sku): {"WEB-S05.TERM": {
            "sku": sku, "offerTermCode": "TERM", "effectiveDate": "2025-01-01T00:00:00Z",
            "termAttributes": {}, "priceDimensions": {"WEB-S05.TERM.RATE": {
                "rateCode": "WEB-S05.TERM.RATE", "description": "monthly storage rate",
                "unit": unit, "beginRange": "0", "endRange": "Inf", "appliesTo": [],
                "pricePerUnit": {(currency): amount}
            }}
        }}}}
    });
    if let Some(present_usage_type) = usage_type {
        let products = offer.get_mut("products")?.as_object_mut()?;
        let product = products.get_mut(sku)?.as_object_mut()?;
        let attributes = product.get_mut("attributes")?.as_object_mut()?;
        attributes.insert("usagetype".to_owned(), json!(present_usage_type));
    }
    let bytes = serde_json::to_vec(&offer).ok()?;
    let index = ingest_offer_file(Partition::Aws, region.clone(), &bytes).ok()?;
    let at = PriceInstant::parse("2025-06-01T00:00:00Z").ok()?;
    let resolved = resolve_rate(
        &index,
        RateQuery {
            region: &region,
            sku,
            dimensions: &[
                ("regionCode", "us-east-1"),
                ("servicecode", servicecode),
                ("volumeApiName", volume_api_name),
                ("usagetype", usage_type.unwrap_or("")),
            ],
            term_type,
            dimension_code: "WEB-S05.TERM.RATE",
            currency: Currency::parse(currency).ok()?,
            at,
            tier: 0,
        },
    )
    .ok()?;
    MonthlyRateEvidence::from_resolved(
        resolved,
        &region,
        at,
        expected_sku,
        match expected_volume_api_name {
            "gp2" => VolumeApiName::Gp2,
            "gp3" => VolumeApiName::Gp3,
            "io1" => VolumeApiName::Io1,
            "io2" => VolumeApiName::Io2,
            "st1" => VolumeApiName::St1,
            "sc1" => VolumeApiName::Sc1,
            "standard" => VolumeApiName::Standard,
            _ => return None,
        },
    )
}

fn stopped_evidence(observed: i128) -> Evidence {
    Evidence {
        resource_kind: ResourceKind::EbsVolume,
        volume_api_name: Some(VolumeApiName::Gp3),
        instance_state: Some(InstanceState::Stopped),
        instance_volume_attached: Some(true),
        claim_state: None,
        kubernetes_references: Some(super::KubernetesReferenceState::Unreferenced),
        observation_window_days: Some(90),
        observed_days: Some(observed),
        dependency_scope_complete: Some(true),
        protected: false,
        retained: false,
        provisioned_gib: Some(100),
        priced_gib: Some(100),
        monthly_rate: monthly_rate("USD", "0.005", "OnDemand", "GB-Mo"),
        price_scope_complete: true,
    }
}

fn unclaimed_evidence(observed: i128) -> Evidence {
    Evidence {
        claim_state: Some(ClaimState::Released),
        instance_state: None,
        observation_window_days: Some(90),
        ..stopped_evidence(observed)
    }
}

fn unbound_evidence(observed: i128) -> Evidence {
    Evidence {
        claim_state: Some(ClaimState::Unbound),
        ..unclaimed_evidence(observed)
    }
}

#[test]
fn stopped_priced_when_proven_days_meet_threshold() {
    let o = classify(STOPPED, &stopped_evidence(31));
    assert_eq!(
        o,
        Outcome::Match {
            check: STOPPED,
            observed_days: 31,
            component: Component::Priced {
                monthly_micros: 500_000
            },
        }
    );
}

#[test]
fn public_classifier_rejects_rate_from_another_region() {
    let evidence = stopped_evidence(31);
    let region = Region::parse("us-west-2").expect("valid fixture region");
    assert_eq!(
        super::classify(STOPPED, &evidence, &region),
        Outcome::NotAssessed(Unknown::PriceRegionMismatch)
    );
}

#[test]
fn released_claim_priced_only_by_unclaimed_check() {
    let o = classify(UNCLAIMED, &unclaimed_evidence(31));
    assert_eq!(
        o,
        Outcome::Match {
            check: UNCLAIMED,
            observed_days: 31,
            component: Component::Priced {
                monthly_micros: 500_000
            },
        }
    );
}

#[test]
fn unbound_claim_matches_unclaimed_check() {
    let o = classify(UNCLAIMED, &unbound_evidence(31));
    assert!(matches!(
        o,
        Outcome::Match {
            check: UNCLAIMED,
            ..
        }
    ));
}

#[test]
fn stopped_threshold_one_below_is_near_miss() {
    assert_eq!(
        classify(STOPPED, &stopped_evidence(30)),
        Outcome::NoMatch(Exclusion::BelowThreshold)
    );
}

#[test]
fn stopped_threshold_exact_equality_matches() {
    assert!(matches!(
        classify(STOPPED, &stopped_evidence(31)),
        Outcome::Match { .. }
    ));
}

#[test]
fn stopped_exact_contract_boundary_is_near_miss() {
    assert_eq!(
        classify(STOPPED, &stopped_evidence(30)),
        Outcome::NoMatch(Exclusion::BelowThreshold)
    );
}

#[test]
fn unclaimed_threshold_one_below_is_near_miss() {
    assert_eq!(
        classify(UNCLAIMED, &unclaimed_evidence(30)),
        Outcome::NoMatch(Exclusion::BelowThreshold)
    );
}

#[test]
fn unclaimed_threshold_one_above_matches() {
    assert!(matches!(
        classify(UNCLAIMED, &unclaimed_evidence(32)),
        Outcome::Match { .. }
    ));
}

#[test]
fn stopped_volume_without_proven_attachment_is_not_assessed() {
    let mut evidence = stopped_evidence(31);
    evidence.instance_volume_attached = None;
    assert_eq!(
        classify(STOPPED, &evidence),
        Outcome::NotAssessed(Unknown::MissingVolumeAttachment)
    );
}

#[test]
fn unclaimed_volume_with_missing_or_live_kubernetes_reference_is_rejected() {
    let mut evidence = unclaimed_evidence(31);
    evidence.kubernetes_references = None;
    assert_eq!(
        classify(UNCLAIMED, &evidence),
        Outcome::NotAssessed(Unknown::MissingKubernetesReferences)
    );

    let mut next_evidence = unclaimed_evidence(31);
    next_evidence.kubernetes_references = Some(super::KubernetesReferenceState::Referenced);
    assert_eq!(
        classify(UNCLAIMED, &next_evidence),
        Outcome::NoMatch(Exclusion::ActiveCounterexample)
    );
}

#[test]
fn stopped_hygiene_flag_without_rates_is_explicitly_unpriced() {
    let ev = Evidence {
        provisioned_gib: None,
        priced_gib: None,
        monthly_rate: None,
        price_scope_complete: false,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::MissingQuantity),
        }
    );
}

#[test]
fn incomplete_price_scope_is_explicitly_unpriced() {
    let ev = Evidence {
        price_scope_complete: false,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::MissingPriceScope),
        }
    );
}

#[test]
fn monthly_rate_evidence_requires_monthly_on_demand_source_rate() {
    assert!(monthly_rate("USD", "0.005", "OnDemand", "GB-Mo").is_some());
    assert!(
        monthly_rate_for_offer(
            "USD",
            "0.005",
            "OnDemand",
            "GB-Mo",
            "WEB-S05",
            "WEB-S05",
            "Storage",
            "AmazonEC2",
            "gp3",
            "gp3",
            None
        )
        .is_none()
    );
    assert!(
        monthly_rate_for_offer(
            "USD",
            "0.005",
            "OnDemand",
            "GB-Mo",
            "WEB-S05",
            "WEB-S05",
            "Storage",
            "AmazonEC2",
            "gp3",
            "gp3",
            Some("EBS:VolumeUsage.gp2")
        )
        .is_none()
    );
    assert!(
        monthly_rate_for_offer(
            "USD",
            "0.005",
            "OnDemand",
            "GB-Mo",
            "WEB-S05",
            "WEB-S05",
            "Storage",
            "AmazonEC2",
            "gp3",
            "gp3",
            Some("EBS:VolumeUsage.gp3-extra")
        )
        .is_none()
    );
    assert!(monthly_rate("USD", "0.005", "Reserved", "GB-Mo").is_none());
    assert!(monthly_rate("USD", "0.005", "OnDemand", "GB").is_none());
    assert!(
        monthly_rate_for_offer(
            "USD",
            "0.005",
            "OnDemand",
            "GB-Mo",
            "OTHER-SKU",
            "WEB-S05",
            "Storage",
            "AmazonEC2",
            "gp3",
            "gp3",
            Some("EBS:VolumeUsage.gp3"),
        )
        .is_none()
    );
    assert!(
        monthly_rate_for_offer(
            "USD",
            "0.005",
            "OnDemand",
            "GB-Mo",
            "WEB-S05",
            "WEB-S05",
            "Compute Instance",
            "AmazonEC2",
            "gp3",
            "gp3",
            Some("EBS:VolumeUsage.gp3"),
        )
        .is_none()
    );
    assert!(
        monthly_rate_for_offer(
            "USD",
            "0.005",
            "OnDemand",
            "GB-Mo",
            "WEB-S05",
            "WEB-S05",
            "Storage",
            "AmazonS3",
            "gp3",
            "gp3",
            Some("EBS:VolumeUsage.gp3")
        )
        .is_none()
    );
    assert!(
        monthly_rate_for_offer(
            "USD",
            "0.005",
            "OnDemand",
            "GB-Mo",
            "WEB-S05",
            "WEB-S05",
            "Storage",
            "AmazonEC2",
            "gp2",
            "gp3",
            Some("EBS:VolumeUsage.gp2"),
        )
        .is_none()
    );
    assert!(
        monthly_rate_for_offer(
            "USD",
            "0.005",
            "OnDemand",
            "GB-Mo",
            "WEB-S05",
            "WEB-S05",
            "Storage",
            "AmazonEC2",
            "gp3",
            "gp2",
            Some("EBS:VolumeUsage.gp3"),
        )
        .is_none()
    );
}

#[test]
fn all_supported_volume_api_names_bind_their_capacity_meter()
-> Result<(), Box<dyn std::error::Error>> {
    for (api_name, api_value) in [
        (VolumeApiName::Gp2, "gp2"),
        (VolumeApiName::Gp3, "gp3"),
        (VolumeApiName::Io1, "io1"),
        (VolumeApiName::Io2, "io2"),
        (VolumeApiName::St1, "st1"),
        (VolumeApiName::Sc1, "sc1"),
        (VolumeApiName::Standard, "standard"),
    ] {
        let usage_type = format!("EBS:VolumeUsage.{api_value}");
        let rate = monthly_rate_for_offer(
            "USD",
            "0.005",
            "OnDemand",
            "GB-Mo",
            "WEB-S05",
            "WEB-S05",
            "Storage",
            "AmazonEC2",
            api_value,
            api_value,
            Some(&usage_type),
        )
        .ok_or("supported EBS capacity meter was rejected")?;
        assert_eq!(rate.volume_api_name(), api_name);
        assert_eq!(
            classify(
                STOPPED,
                &Evidence {
                    volume_api_name: Some(api_name),
                    monthly_rate: Some(rate),
                    ..stopped_evidence(40)
                },
            ),
            Outcome::Match {
                check: STOPPED,
                observed_days: 40,
                component: Component::Priced {
                    monthly_micros: 500_000,
                },
            }
        );
    }
    Ok(())
}

#[test]
fn capacity_meter_must_match_volume_api_name() {
    let ev = Evidence {
        volume_api_name: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::MissingRate),
        }
    );
}

#[test]
fn non_monthly_and_fractional_micro_rates_never_price() {
    let wrong_unit = Evidence {
        monthly_rate: monthly_rate("USD", "0.005", "OnDemand", "GB"),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &wrong_unit),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::MissingRate),
        }
    );
    let fractional_micro = Evidence {
        monthly_rate: monthly_rate("USD", "0.00000001", "OnDemand", "GB-Mo"),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &fractional_micro),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::MissingRate),
        }
    );
}

#[test]
fn non_usd_rate_stays_explicitly_unpriced() {
    assert!(monthly_rate("EUR", "0.005", "OnDemand", "GB-Mo").is_some());
    let ev = Evidence {
        monthly_rate: monthly_rate("EUR", "0.005", "OnDemand", "GB-Mo"),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::UnsupportedCurrency),
        }
    );

    let next_ev = Evidence {
        monthly_rate: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &next_ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::MissingRate),
        }
    );
}

#[test]
fn unresolved_rate_is_explicitly_unpriced_not_zero() {
    let ev = Evidence {
        monthly_rate: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::MissingRate),
        }
    );
}

#[test]
fn quantity_mismatch_never_prices_partial() {
    let ev = Evidence {
        priced_gib: Some(60),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::QuantityMismatch),
        }
    );
}

#[test]
fn missing_instance_state_is_unknown_for_stopped_check() {
    let ev = Evidence {
        instance_state: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::NotAssessed(Unknown::MissingInstanceState)
    );
}

#[test]
fn missing_claim_state_is_unknown_for_unclaimed_check() {
    let ev = Evidence {
        claim_state: None,
        ..unclaimed_evidence(20)
    };
    assert_eq!(
        classify(UNCLAIMED, &ev),
        Outcome::NotAssessed(Unknown::MissingClaimState)
    );
}

#[test]
fn missing_window_is_unknown() {
    let ev = Evidence {
        observation_window_days: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::NotAssessed(Unknown::MissingObservationWindow)
    );
}

#[test]
fn missing_observations_are_unknown() {
    let ev = Evidence {
        observed_days: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::NotAssessed(Unknown::MissingObservations)
    );
}

#[test]
fn window_below_lookback_is_unknown() {
    let ev = Evidence {
        observation_window_days: Some(89),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::NotAssessed(Unknown::ShortLookback)
    );
    let next_ev = Evidence {
        observation_window_days: Some(89),
        ..unclaimed_evidence(31)
    };
    assert_eq!(
        classify(UNCLAIMED, &next_ev),
        Outcome::NotAssessed(Unknown::ShortLookback)
    );
}

#[test]
fn missing_dependency_scope_is_unknown() {
    let ev = Evidence {
        dependency_scope_complete: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::NotAssessed(Unknown::MissingDependencyScope)
    );
}

#[test]
fn incomplete_dependency_scope_is_unknown() {
    let ev = Evidence {
        dependency_scope_complete: Some(false),
        ..unclaimed_evidence(20)
    };
    assert_eq!(
        classify(UNCLAIMED, &ev),
        Outcome::NotAssessed(Unknown::IncompleteDependencyScope)
    );
}

#[test]
fn protection_blocks_cleanup_guidance() {
    let ev = Evidence {
        protected: true,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::NoMatch(Exclusion::Protected)
    );
}

#[test]
fn retention_blocks_cleanup_guidance() {
    let ev = Evidence {
        retained: true,
        ..unclaimed_evidence(20)
    };
    assert_eq!(
        classify(UNCLAIMED, &ev),
        Outcome::NoMatch(Exclusion::Retained)
    );
}

#[test]
fn running_instance_is_active_counterexample() {
    let ev = Evidence {
        instance_state: Some(InstanceState::Running),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::NoMatch(Exclusion::ActiveCounterexample)
    );
}

#[test]
fn bound_claim_is_active_counterexample() {
    let ev = Evidence {
        claim_state: Some(ClaimState::Bound),
        ..unclaimed_evidence(20)
    };
    assert_eq!(
        classify(UNCLAIMED, &ev),
        Outcome::NoMatch(Exclusion::ActiveCounterexample)
    );
}

#[test]
fn adjacent_and_invalid_observations_fail_closed() {
    let ev = Evidence {
        observation_window_days: Some(90),
        observed_days: Some(91),
        ..stopped_evidence(91)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::NotAssessed(Unknown::InconsistentObservation)
    );
    let next_ev = Evidence {
        observed_days: Some(-1),
        ..stopped_evidence(-1)
    };
    assert_eq!(
        classify(STOPPED, &next_ev),
        Outcome::NotAssessed(Unknown::InvalidQuantity)
    );
}

#[test]
fn negative_quantity_is_invalid_not_priced() {
    let ev = Evidence {
        provisioned_gib: Some(-5),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::NotAssessed(Unknown::InvalidQuantity)
    );
}

#[test]
fn negative_rate_is_invalid_not_priced() {
    let ev = Evidence {
        monthly_rate: monthly_rate("USD", "0", "OnDemand", "GB-Mo"),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::NotAssessed(Unknown::InvalidRate)
    );
}

#[test]
fn overflow_is_not_assessed_not_panicked() {
    let ev = Evidence {
        provisioned_gib: Some(i128::MAX),
        priced_gib: Some(i128::MAX),
        monthly_rate: monthly_rate("USD", "0.005", "OnDemand", "GB-Mo"),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::NotAssessed(Unknown::ArithmeticOverflow)
    );

    let next_ev = Evidence {
        provisioned_gib: Some(i128::MAX),
        priced_gib: Some(i128::MAX),
        monthly_rate: monthly_rate("USD", "0.005", "OnDemand", "GB-Mo"),
        ..unclaimed_evidence(31)
    };
    assert_eq!(
        classify(UNCLAIMED, &next_ev),
        Outcome::NotAssessed(Unknown::ArithmeticOverflow)
    );
}

#[test]
fn wrong_kind_never_matches_either_check() {
    let ev = Evidence {
        resource_kind: ResourceKind::Snapshot,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, &ev),
        Outcome::NoMatch(Exclusion::WrongKind)
    );
    let next_ev = Evidence {
        resource_kind: ResourceKind::Snapshot,
        ..unclaimed_evidence(20)
    };
    assert_eq!(
        classify(UNCLAIMED, &next_ev),
        Outcome::NoMatch(Exclusion::WrongKind)
    );
}

#[test]
fn each_volume_matches_exactly_one_id() {
    let stopped = stopped_evidence(40);
    let a = classify(STOPPED, &stopped);
    let b = classify(UNCLAIMED, &stopped);
    assert!(matches!(
        a,
        Outcome::Match {
            check: CheckId::StoppedInstanceRetention,
            ..
        }
    ));
    assert_eq!(b, Outcome::NotAssessed(Unknown::MissingClaimState));
    let unclaimed = unclaimed_evidence(31);
    let next_a = classify(STOPPED, &unclaimed);
    let next_b = classify(UNCLAIMED, &unclaimed);
    assert_eq!(next_a, Outcome::NotAssessed(Unknown::MissingInstanceState));
    assert!(matches!(
        next_b,
        Outcome::Match {
            check: CheckId::UnclaimedKubernetesDisk,
            ..
        }
    ));
}

#[test]
fn duplicate_evidence_is_idempotent() {
    let ev = stopped_evidence(40);
    let first = classify(STOPPED, &ev);
    let second = classify(STOPPED, &ev);
    assert_eq!(first, second);
}

#[test]
fn rejected_case_after_success_leaves_no_stale_savings() {
    let first = classify(STOPPED, &stopped_evidence(40));
    assert!(matches!(
        first,
        Outcome::Match {
            component: Component::Priced { .. },
            ..
        }
    ));
    let mut adverse = stopped_evidence(40);
    adverse.dependency_scope_complete = None;
    let second = classify(STOPPED, &adverse);
    assert_eq!(
        second,
        Outcome::NotAssessed(Unknown::MissingDependencyScope)
    );
    let mut active = stopped_evidence(40);
    active.instance_state = Some(InstanceState::Running);
    let third = classify(STOPPED, &active);
    assert_eq!(third, Outcome::NoMatch(Exclusion::ActiveCounterexample));
}

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::StoppedInstanceRetention.as_str(),
        "ebs.stopped_instance_retention"
    );
    assert_eq!(
        CheckId::UnclaimedKubernetesDisk.as_str(),
        "ebs.unclaimed_kubernetes_disk"
    );
}

#[test]
fn rule_table_describes_each_id() {
    assert_eq!(rule(STOPPED).threshold_days, 31);
    assert_eq!(rule(STOPPED).lookback_days, 90);
    assert_eq!(rule(STOPPED).unit, "billed GiB-month; USD/month");
    assert_eq!(rule(UNCLAIMED).threshold_days, 31);
    assert_eq!(rule(UNCLAIMED).lookback_days, 90);
    assert_eq!(rule(UNCLAIMED).unit, "billed GiB-month; USD/month");
    assert_eq!(RULES.len(), 2);
    assert_eq!(
        RULES.first().map(|rule| rule.id),
        Some("ebs.stopped_instance_retention")
    );
    assert_eq!(
        RULES.get(1).map(|rule| rule.id),
        Some("ebs.unclaimed_kubernetes_disk")
    );
    assert_eq!(RULES.first().map(|rule| rule.id), Some(STOPPED.as_str()));
    assert_eq!(RULES.get(1).map(|rule| rule.id), Some(UNCLAIMED.as_str()));
    assert_ne!(
        RULES.first().map(|rule| rule.id),
        RULES.get(1).map(|rule| rule.id)
    );
}
