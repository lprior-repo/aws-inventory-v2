use super::*;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

fn dynamo_resource(id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let kind = Kind::parse("AWS::DynamoDB::Table")?;
    let id = ResourceId::parse(id)?;
    Ok(ResourceKey {
        account,
        region,
        kind,
        id,
    })
}

fn dynamo_binding(
    check: CheckId,
    subject: &str,
    source: &str,
    evidence_byte: u8,
    period: u64,
) -> DynamoDbBinding {
    DynamoDbBinding {
        resource: dynamo_resource(subject).expect("valid dynamodb resource"),
        source: source.to_string(),
        stable_id: consumer::dynamo_finding_version(
            check.as_str().as_bytes(),
            b"1",
            subject,
            source.as_bytes(),
            crate::evidence::fact::AmountBasis::Gross { usd_micros: 1 },
            evidence_byte,
            period,
        )
        .expect("valid dynamodb stable identity")
        .stable_id(),
        evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
        period,
    }
}

fn deployed_ev() -> DynamoDbEvidence {
    DynamoDbEvidence {
        deployed_table: true,
        billing_mode: BillingMode::Provisioned,
        scaling_policy_observed: true,
        interval_observed: true,
        scope_observed: true,
        min_capacity_observed: true,
        demand_observed: true,
        interval_hours: 720,
        dependency_scope: 1,
        read_min_capacity: 0,
        write_min_capacity: 0,
        read_demand_floor: 0,
        write_demand_floor: 0,
        billing_quantity_observed: false,
        provisioned_request_units: 0,
        on_demand_request_units: 0,
        costs_observed: false,
        provisioned_rate_micros_per_request: 0,
        on_demand_rate_micros_per_request: 0,
        age_days: 45,
        protected: false,
        retained: false,
    }
}

/// Premium evidence: provisioned minimum exceeds the measured demand floor by
/// `excess_units` on each side over `interval_hours`.
fn premium_ev(excess_units: i128, interval_hours: i128, age_days: i128) -> DynamoDbEvidence {
    DynamoDbEvidence {
        read_min_capacity: excess_units,
        write_min_capacity: excess_units,
        read_demand_floor: 0,
        write_demand_floor: 0,
        interval_hours,
        age_days,
        ..deployed_ev()
    }
}

/// Billing evidence: provisioned cost exceeds the validated on-demand estimate
/// by `delta` USD micros per month.
fn billing_ev(delta: i128) -> DynamoDbEvidence {
    DynamoDbEvidence {
        // Premium-only observations are absent from this ID's evidence.
        scaling_policy_observed: false,
        min_capacity_observed: false,
        demand_observed: false,
        billing_quantity_observed: true,
        provisioned_request_units: 1,
        on_demand_request_units: 1,
        costs_observed: true,
        provisioned_rate_micros_per_request: 100,
        on_demand_rate_micros_per_request: 100 - delta,
        ..deployed_ev()
    }
}

fn premium_input(subject: &str, excess_units: i128) -> DynamoDbInput {
    DynamoDbInput {
        binding: dynamo_binding(
            CheckId::AutoscalingMinimumPremium,
            subject,
            "cur://dynamodb",
            23,
            17,
        ),
        check: CheckId::AutoscalingMinimumPremium,
        evidence: premium_ev(excess_units, 720, 45),
    }
}

fn billing_input(subject: &str, delta: i128) -> DynamoDbInput {
    DynamoDbInput {
        binding: dynamo_binding(
            CheckId::ProvisionedVsOnDemand,
            subject,
            "cur://dynamodb",
            24,
            18,
        ),
        check: CheckId::ProvisionedVsOnDemand,
        evidence: billing_ev(delta),
    }
}

fn request(inputs: Vec<DynamoDbInput>, rates: DynamoDbRates) -> DynamoDbRequest {
    DynamoDbRequest {
        inputs,
        rates,
        policy: DynamoDbPolicy::default_policy(),
    }
}

fn assess_against(
    request: &DynamoDbRequest,
    authoritative: &[DynamoDbInput],
) -> DynamoDbAssessment {
    let keys: Vec<_> = authoritative
        .iter()
        .map(|input| input.binding.resource.clone())
        .collect::<Vec<_>>();
    let findings: Vec<_> = authoritative
        .iter()
        .map(consumer::dynamo_finding_for_input)
        .collect::<Result<Vec<_>, _>>()
        .expect("valid authoritative findings");
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let view = consumer::view_for(&finding_refs, &keys).expect("valid authoritative view");
    assess_dynamodb(&view, request)
}

fn assess_authoritative(request: &DynamoDbRequest) -> DynamoDbAssessment {
    assess_against(request, &request.inputs)
}

#[test]
fn stable_ids_and_sources_are_independent() {
    assert_eq!(
        CheckId::AutoscalingMinimumPremium.as_str(),
        "wdynamodb03.autoscaling_minimum_premium"
    );
    assert_eq!(
        CheckId::ProvisionedVsOnDemand.as_str(),
        "wdynamodb03.provisioned_vs_on_demand"
    );
    assert_eq!(
        CheckId::AutoscalingMinimumPremium.source_unit(),
        (
            "DescribeTable+DescribeScalingPolicies+CloudWatch",
            "RCU/WCU-hour"
        )
    );
    assert_eq!(
        CheckId::ProvisionedVsOnDemand.source_unit(),
        (
            "DescribeTable+CloudWatch+validated AWS Price List",
            "request-unit/month"
        )
    );
    for check in [
        CheckId::AutoscalingMinimumPremium,
        CheckId::ProvisionedVsOnDemand,
    ] {
        assert_eq!(check.eligible_kind(), "AWS::DynamoDB::Table");
    }
}

/// The core recovery: the full provisioned cost is NEVER priced as excess.
/// The premium is the demand-bounded excess over the comparable rate.
#[test]
fn premium_is_demand_bounded_not_full_provisioned_cost() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(1);
    // Excess 2+2 units over 720 hours at 1 micro/unit-hour = 2880 micros.
    // The full provisioned minimum would be 1440*720 = 1_036_800.
    assert_eq!(
        classify(
            CheckId::AutoscalingMinimumPremium,
            premium_ev(2, 720, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 2880
        }
    );
    assert_ne!(
        classify(
            CheckId::AutoscalingMinimumPremium,
            premium_ev(2, 720, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 1_036_800
        }
    );
    // Demand floor at the minimum => no excess, active counterexample.
    let no_excess = DynamoDbEvidence {
        read_min_capacity: 5,
        write_min_capacity: 5,
        read_demand_floor: 5,
        write_demand_floor: 5,
        ..premium_ev(5, 720, 45)
    };
    assert_eq!(
        classify(CheckId::AutoscalingMinimumPremium, no_excess, policy, rates),
        Classification::NotEligible
    );
    // Demand above the minimum also cannot price.
    let demand_above = DynamoDbEvidence {
        read_min_capacity: 5,
        write_min_capacity: 5,
        read_demand_floor: 8,
        write_demand_floor: 6,
        ..premium_ev(5, 720, 45)
    };
    assert_eq!(
        classify(
            CheckId::AutoscalingMinimumPremium,
            demand_above,
            policy,
            rates
        ),
        Classification::NotEligible
    );
}

/// Each ID consumes only its own evidence: the billing check ignores scaling
/// evidence and vice versa; both demand a deployed provisioned table.
#[test]
fn ids_isolate_their_evidence_and_priced_components() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(1);
    let premium_without_costs = DynamoDbEvidence {
        billing_quantity_observed: true,
        provisioned_request_units: 1,
        on_demand_request_units: 1,
        ..premium_ev(2, 720, 45)
    };
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            premium_without_costs,
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingCosts)
    );
    assert_eq!(
        classify(
            CheckId::AutoscalingMinimumPremium,
            DynamoDbEvidence {
                scaling_policy_observed: true,
                min_capacity_observed: true,
                demand_observed: true,
                ..billing_ev(50)
            },
            policy,
            rates,
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            billing_ev(50),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 50
        }
    );
    assert_eq!(
        classify(
            CheckId::AutoscalingMinimumPremium,
            premium_ev(2, 720, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 2880
        }
    );
    // Not deployed: unknown, no savings, for both IDs.
    for check in [
        CheckId::AutoscalingMinimumPremium,
        CheckId::ProvisionedVsOnDemand,
    ] {
        let not_deployed = DynamoDbEvidence {
            deployed_table: false,
            ..deployed_ev()
        };
        assert_eq!(
            classify(check, not_deployed, policy, rates),
            Classification::NotAssessed(NotAssessedReason::MissingDeployment)
        );
        // On-demand tables never match either check.
        let on_demand = DynamoDbEvidence {
            billing_mode: BillingMode::OnDemand,
            ..deployed_ev()
        };
        assert_eq!(
            classify(check, on_demand, policy, rates),
            Classification::NotEligible
        );
        // Unknown billing mode never matches.
        let unknown_mode = DynamoDbEvidence {
            billing_mode: BillingMode::Unknown,
            ..deployed_ev()
        };
        assert_eq!(
            classify(check, unknown_mode, policy, rates),
            Classification::NotEligible
        );
    }
}

#[test]
fn premium_rejects_negative_request_units_through_consumer_and_recovers() {
    for negative_field in 0..2 {
        let valid = premium_input("tbl-0abc1234", 2);
        let mut adverse = valid.clone();
        match negative_field {
            0 => adverse.evidence.provisioned_request_units = -1,
            1 => adverse.evidence.on_demand_request_units = -1,
            _ => unreachable!(),
        }

        let assessment =
            assess_authoritative(&request(vec![adverse.clone()], DynamoDbRates::resolved(1)));
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidEvidence)
        );
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        let error = consumer::project(adverse, Some(1), true)
            .expect_err("negative premium request units cannot produce savings CSV");
        assert!(error.contains("NotPriced"));
        assert!(error.contains("InvalidEvidence"));

        let recovered =
            consumer::project(valid, Some(1), true).expect("valid same-subject evidence recovers");
        assert!(recovered.contains(",0.002880,USD,monthly,known"));
    }
}

#[test]
fn billing_does_not_inherit_premium_only_evidence_gates() {
    let evidence = DynamoDbEvidence {
        scaling_policy_observed: false,
        min_capacity_observed: false,
        demand_observed: false,
        ..billing_ev(50)
    };
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            evidence,
            DynamoDbPolicy::default_policy(),
            DynamoDbRates::resolved(1),
        ),
        Classification::Priced {
            monthly_savings: 50
        }
    );
}

#[test]
fn removing_required_evidence_yields_unknown_not_savings() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(1);
    let cases = [
        (
            DynamoDbEvidence {
                scaling_policy_observed: false,
                ..deployed_ev()
            },
            NotAssessedReason::MissingScalingPolicy,
        ),
        (
            DynamoDbEvidence {
                interval_observed: false,
                ..deployed_ev()
            },
            NotAssessedReason::MissingObservationInterval,
        ),
        (
            DynamoDbEvidence {
                interval_hours: 0,
                ..deployed_ev()
            },
            NotAssessedReason::InvalidEvidence,
        ),
        (
            DynamoDbEvidence {
                dependency_scope: 0,
                ..deployed_ev()
            },
            NotAssessedReason::InvalidEvidence,
        ),
        (
            DynamoDbEvidence {
                scope_observed: false,
                ..deployed_ev()
            },
            NotAssessedReason::MissingDependencyScope,
        ),
        (
            DynamoDbEvidence {
                min_capacity_observed: false,
                ..deployed_ev()
            },
            NotAssessedReason::MissingCapacity,
        ),
        (
            DynamoDbEvidence {
                demand_observed: false,
                ..deployed_ev()
            },
            NotAssessedReason::MissingDemand,
        ),
    ];
    for (evidence, reason) in cases {
        assert_eq!(
            classify(CheckId::AutoscalingMinimumPremium, evidence, policy, rates),
            Classification::NotAssessed(reason)
        );
    }
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            cases[1].0.clone(),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            cases[4].0.clone(),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            cases[2].0.clone(),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidEvidence)
    );
    // Costs are required only by the billing ID.
    let no_costs = DynamoDbEvidence {
        costs_observed: false,
        ..billing_ev(50)
    };
    assert_eq!(
        classify(CheckId::ProvisionedVsOnDemand, no_costs, policy, rates),
        Classification::NotAssessed(NotAssessedReason::MissingCosts)
    );
    // Negative evidence is invalid, not zero demand.
    let negative = DynamoDbEvidence {
        read_min_capacity: -1,
        ..premium_ev(2, 720, 45)
    };
    assert_eq!(
        classify(CheckId::AutoscalingMinimumPremium, negative, policy, rates),
        Classification::NotAssessed(NotAssessedReason::InvalidEvidence)
    );
    let negative_cost = DynamoDbEvidence {
        billing_quantity_observed: true,
        provisioned_request_units: 1_000_000,
        on_demand_request_units: 1_000_000,
        provisioned_rate_micros_per_request: -1,
        ..billing_ev(50)
    };
    assert_eq!(
        classify(CheckId::ProvisionedVsOnDemand, negative_cost, policy, rates),
        Classification::NotAssessed(NotAssessedReason::InvalidEvidence)
    );
    // Unresolved rate is not-assessed, never priced at a guess.
    assert_eq!(
        classify(
            CheckId::AutoscalingMinimumPremium,
            premium_ev(2, 720, 45),
            policy,
            DynamoDbRates::unresolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::AutoscalingMinimumPremium,
            premium_ev(2, 720, 45),
            policy,
            DynamoDbRates::resolved(-1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidEvidence)
    );
    // Overflow is not-assessed.
    assert_eq!(
        classify(
            CheckId::AutoscalingMinimumPremium,
            premium_ev(i128::MAX / 2, i128::MAX / 2, 45),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

/// On-demand more expensive than provisioned (negative delta) is an active
/// counterexample for the billing comparison, not a savings.
#[test]
fn billing_comparison_rejects_nonpositive_and_checks_thresholds() {
    assert_eq!(
        super::flux_core::rate_delta(2, 5),
        Some(-3),
        "the raw rate-delta helper is signed; only classification makes negative savings ineligible"
    );
    let policy = DynamoDbPolicy::default_policy();
    let on_demand_costlier = DynamoDbEvidence {
        billing_quantity_observed: true,
        provisioned_request_units: 1_000_000,
        on_demand_request_units: 1_000_000,
        provisioned_rate_micros_per_request: 10,
        on_demand_rate_micros_per_request: 11,
        costs_observed: true,
        ..billing_ev(50)
    };
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            on_demand_costlier,
            policy,
            DynamoDbRates::resolved(1)
        ),
        Classification::NotEligible
    );
    let equal = DynamoDbEvidence {
        billing_quantity_observed: true,
        provisioned_request_units: 1_000_000,
        on_demand_request_units: 1_000_000,
        provisioned_rate_micros_per_request: 10,
        on_demand_rate_micros_per_request: 10,
        costs_observed: true,
        ..billing_ev(50)
    };
    let mismatched_quantity = DynamoDbEvidence {
        provisioned_request_units: 1_000_000,
        on_demand_request_units: 999_999,
        ..billing_ev(50)
    };
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            mismatched_quantity,
            policy,
            DynamoDbRates::resolved(1)
        ),
        Classification::NotAssessed(NotAssessedReason::MissingComparableQuantity)
    );
    let unbound_quantity = DynamoDbEvidence {
        billing_quantity_observed: false,
        ..billing_ev(50)
    };
    let negative_quantities = DynamoDbEvidence {
        billing_quantity_observed: true,
        provisioned_request_units: -1,
        on_demand_request_units: -1,
        ..billing_ev(50)
    };
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            negative_quantities,
            policy,
            DynamoDbRates::resolved(1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidEvidence)
    );
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            unbound_quantity,
            policy,
            DynamoDbRates::resolved(1)
        ),
        Classification::NotAssessed(NotAssessedReason::MissingComparableQuantity)
    );
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            equal,
            policy,
            DynamoDbRates::resolved(1)
        ),
        Classification::NotEligible
    );
    // Exact threshold either side.
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            billing_ev(10),
            policy,
            DynamoDbRates::resolved(1)
        ),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            billing_ev(9),
            policy,
            DynamoDbRates::resolved(1)
        ),
        Classification::BelowThreshold { monthly_delta: 9 }
    );
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            billing_ev(11),
            policy,
            DynamoDbRates::resolved(1)
        ),
        Classification::Priced {
            monthly_savings: 11
        }
    );
    let sub_micros_per_month = DynamoDbEvidence {
        provisioned_rate_micros_per_request: 1,
        on_demand_rate_micros_per_request: 0,
        interval_hours: 721,
        ..billing_ev(1)
    };
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            sub_micros_per_month,
            policy,
            DynamoDbRates::resolved(1),
        ),
        Classification::NotEligible
    );
    // The same measured rate and quantity are normalized to a 720-hour month.
    for (interval_hours, expected) in [
        (
            360,
            Classification::Priced {
                monthly_savings: 20,
            },
        ),
        (
            720,
            Classification::Priced {
                monthly_savings: 10,
            },
        ),
        (1_440, Classification::BelowThreshold { monthly_delta: 5 }),
    ] {
        assert_eq!(
            classify(
                CheckId::ProvisionedVsOnDemand,
                DynamoDbEvidence {
                    interval_hours,
                    ..billing_ev(10)
                },
                policy,
                DynamoDbRates::resolved(1),
            ),
            expected
        );
    }
    // Premium excess is normalized to a 30-day month regardless of lookback interval.
    let exact_monthly_threshold = DynamoDbPolicy {
        minimum_premium_threshold: 1440,
        ..policy
    };
    for interval_hours in [4, 720, 1_440] {
        assert_eq!(
            classify(
                CheckId::AutoscalingMinimumPremium,
                premium_ev(1, interval_hours, 45),
                exact_monthly_threshold,
                DynamoDbRates::resolved(1),
            ),
            Classification::Priced {
                monthly_savings: 1440
            }
        );
    }
    assert_eq!(
        classify(
            CheckId::AutoscalingMinimumPremium,
            premium_ev(1, 720, 45),
            DynamoDbPolicy {
                minimum_premium_threshold: 1441,
                ..policy
            },
            DynamoDbRates::resolved(1),
        ),
        Classification::BelowThreshold {
            monthly_delta: 1440
        }
    );
}

#[test]
fn protection_and_retention_block_cleanup_guidance_only() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(1);
    for (check, evidence) in [
        (CheckId::AutoscalingMinimumPremium, premium_ev(2, 720, 45)),
        (CheckId::ProvisionedVsOnDemand, billing_ev(50)),
    ] {
        let priced = classify(check, evidence, policy, rates);
        assert!(matches!(priced, Classification::Priced { .. }));
        assert!(decide(check, evidence, priced).cleanup_guidance);
        for blocked in [
            DynamoDbEvidence {
                protected: true,
                ..evidence
            },
            DynamoDbEvidence {
                retained: true,
                ..evidence
            },
        ] {
            let decision = decide(check, blocked, priced);
            assert_eq!(decision.classification, priced);
            assert!(!decision.cleanup_guidance);
        }
    }
    // Retention lookback blocks capacity guidance at the classification level:
    // age below the lookback is not eligible, adjacent age prices.
    assert_eq!(
        classify(
            CheckId::AutoscalingMinimumPremium,
            premium_ev(2, 720, 29),
            policy,
            rates
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::AutoscalingMinimumPremium,
            premium_ev(2, 720, 30),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 2880
        }
    );
    // The billing check is observational; retention does not suppress it.
    assert_eq!(
        classify(
            CheckId::ProvisionedVsOnDemand,
            billing_ev(50),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 50
        }
    );
}

#[test]
fn duplicate_evidence_yields_one_item_per_subject_and_id() {
    let inputs = vec![
        premium_input("tbl-1", 2),
        premium_input("tbl-1", 99),
        billing_input("tbl-2", 50),
        billing_input("tbl-2", 77),
        premium_input("tbl-3", 2),
    ];
    let authoritative = vec![
        premium_input("tbl-1", 2),
        billing_input("tbl-2", 50),
        premium_input("tbl-3", 2),
    ];
    let assessment = assess_against(&request(inputs, DynamoDbRates::resolved(1)), &authoritative);
    let results = assessment.items();
    assert_eq!(results.len(), 3);
    let t1 = results
        .iter()
        .find(|r| {
            r.binding.resource.id.as_str() == "tbl-1"
                && r.check == CheckId::AutoscalingMinimumPremium
        })
        .expect("tbl-1 premium result");
    assert!(matches!(
        t1.classification,
        Classification::Priced {
            monthly_savings: 2880
        }
    ));
    let t2 = results
        .iter()
        .find(|r| {
            r.binding.resource.id.as_str() == "tbl-2" && r.check == CheckId::ProvisionedVsOnDemand
        })
        .expect("tbl-2 billing result");
    assert!(matches!(
        t2.classification,
        Classification::Priced {
            monthly_savings: 50
        }
    ));
    assert_eq!(assessment.priced_total_monthly_savings(), 5810);
}

#[test]
fn same_table_keeps_both_independent_check_ids_in_one_batch() {
    let subject = "tbl-same-table";
    let premium = premium_input(subject, 2);
    let billing = billing_input(subject, 50);
    let findings = [
        consumer::dynamo_finding_for_input(&premium).expect("premium finding"),
        consumer::dynamo_finding_for_input(&billing).expect("billing finding"),
    ];
    let finding_refs = [&findings[0], &findings[1]];
    let key = premium.binding.resource.clone();
    assert_eq!(key, billing.binding.resource);
    let view = consumer::shared_resource_view_for(&finding_refs, &key).expect("shared table view");
    let assessment = assess_dynamodb(
        &view,
        &request(vec![premium, billing], DynamoDbRates::resolved(1)),
    );
    assert_eq!(assessment.items().len(), 2);
    assert_eq!(assessment.publication().len(), 2);
    assert_eq!(assessment.priced_total_monthly_savings(), 2880 + 50);
    for (check, expected) in [
        (CheckId::AutoscalingMinimumPremium, 2880),
        (CheckId::ProvisionedVsOnDemand, 50),
    ] {
        let result = assessment
            .items()
            .iter()
            .find(|result| result.binding.resource.id.as_str() == subject && result.check == check)
            .expect("each policy ID has a result for the shared table");
        assert!(matches!(
            result.classification,
            Classification::Priced { monthly_savings } if monthly_savings == expected
        ));
    }
    assert_eq!(
        assessment.items()[0].binding.resource,
        assessment.items()[1].binding.resource
    );
    assert_ne!(assessment.items()[0].check, assessment.items()[1].check);
}

#[test]
fn invalid_duplicate_cannot_suppress_authentic_publication() {
    for input in [premium_input("tbl-1", 2), billing_input("tbl-2", 50)] {
        let authoritative = [input.clone()];
        for change in 0..2 {
            let mut forged = input.clone();
            match change {
                0 => forged.binding.period += 1,
                1 => forged.binding.evidence_reference = EvidenceReference::from_bytes([99; 32]),
                _ => unreachable!(),
            }
            let forged_first = assess_against(
                &request(
                    vec![forged.clone(), input.clone()],
                    DynamoDbRates::resolved(1),
                ),
                &authoritative,
            );
            let authentic_first = assess_against(
                &request(vec![input.clone(), forged], DynamoDbRates::resolved(1)),
                &authoritative,
            );
            assert_eq!(forged_first, authentic_first);
            assert_eq!(forged_first.publication().len(), 1);
            assert_eq!(
                forged_first.priced_total_monthly_savings(),
                2880.min(50) * 0
                    + 2880 * (input.check == CheckId::AutoscalingMinimumPremium) as i128
                    + 50 * (input.check == CheckId::ProvisionedVsOnDemand) as i128
            );
        }
    }
}

#[test]
fn changed_stable_period_and_evidence_never_reach_publication() {
    for input in [premium_input("tbl-1", 2), billing_input("tbl-2", 50)] {
        let authoritative = [input.clone()];
        let view_findings: Vec<_> = authoritative
            .iter()
            .map(consumer::dynamo_finding_for_input)
            .collect::<Result<Vec<_>, _>>()
            .expect("findings");
        let keys = [input.binding.resource.clone()];
        let finding_refs: Vec<_> = view_findings.iter().collect();
        let view = consumer::view_for(&finding_refs, &keys).expect("view");
        let authentic = assess_dynamodb(
            &view,
            &request(vec![input.clone()], DynamoDbRates::resolved(1)),
        );
        assert_eq!(authentic.publication().len(), 1);
        for change in 0..3 {
            let mut forged = input.clone();
            match change {
                0 => {
                    forged.binding.stable_id = consumer::dynamo_finding_version(
                        input.check.as_str().as_bytes(),
                        b"2",
                        input.binding.resource.id.as_str(),
                        b"cur://dynamodb",
                        crate::evidence::fact::AmountBasis::Gross { usd_micros: 1 },
                        if input.check == CheckId::AutoscalingMinimumPremium {
                            23
                        } else {
                            24
                        },
                        input.binding.period,
                    )
                    .expect("other stable identity")
                    .stable_id()
                }
                1 => forged.binding.period += 1,
                2 => forged.binding.evidence_reference = EvidenceReference::from_bytes([98; 32]),
                _ => unreachable!(),
            }
            let assessment =
                assess_dynamodb(&view, &request(vec![forged], DynamoDbRates::resolved(1)));
            assert_eq!(assessment.items().len(), 1);
            assert_eq!(
                assessment.items()[0].classification,
                Classification::NotAssessed(NotAssessedReason::InvalidBinding)
            );
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            assert!(current_recommendations(&view, &assessment).is_empty());
        }
    }
}

#[test]
fn consumer_rejected_then_recovered_and_no_stale_result() {
    // Rejected: unresolved rate prices nothing, publishes nothing.
    let rejected = assess_authoritative(&request(
        vec![premium_input("tbl-1", 2)],
        DynamoDbRates::unresolved(),
    ));
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    assert!(rejected.publication().is_empty());
    assert!(rejected.items().iter().all(|r| {
        r.classification == Classification::NotAssessed(NotAssessedReason::MissingRate)
    }));
    // Recovery: resolving the rate prices the same subject again.
    let recovered = assess_authoritative(&request(
        vec![premium_input("tbl-1", 2)],
        DynamoDbRates::resolved(1),
    ));
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(recovered.priced_total_monthly_savings(), 2880);
}

#[cfg(test)]
mod consumer {
    use super::*;
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, FactError, Finding,
        ReasonCode,
    };
    use crate::evidence::view::{
        AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
        ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
    };
    use crate::report::csv::savings::{
        BillingPeriod, SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE,
    };
    use crate::report::redaction::{RedactionPolicy, share_view};
    use inventory_core::inventory::AccountId;

    pub(super) fn dynamo_finding_version(
        rule_id: &[u8],
        rule_version: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_byte: u8,
        period: u64,
    ) -> Result<Finding, FactError> {
        dynamo_finding_with_reference(
            rule_id,
            rule_version,
            subject,
            source,
            basis,
            EvidenceReference::from_bytes([evidence_byte; 32]),
            period,
        )
    }

    pub(super) fn dynamo_finding_for_input(input: &DynamoDbInput) -> Result<Finding, FactError> {
        dynamo_finding_with_reference(
            input.check.as_str().as_bytes(),
            b"1",
            input.binding.resource.id.as_str(),
            input.binding.source.as_bytes(),
            AmountBasis::Gross { usd_micros: 1 },
            input.binding.evidence_reference,
            input.binding.period,
        )
    }

    fn dynamo_finding_with_reference(
        rule_id: &[u8],
        rule_version: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_reference: EvidenceReference,
        period: u64,
    ) -> Result<Finding, FactError> {
        let scope = b"aws/123456789012";
        let envelope = Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, scope)?,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_735_689_600_000,
            1000,
            basis,
        )?;
        Finding::new(
            rule_id,
            rule_version,
            subject.as_bytes(),
            source,
            evidence_reference,
            period,
            envelope,
        )
    }

    fn put_section<'a>(
        builder: &mut ViewBuilder<'a>,
        id: &'a str,
        findings: &[&'a Finding],
        keys: &'a [ResourceKey],
        replace: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let coverage: Vec<ResourceCoverageEvidence> = keys
            .iter()
            .map(|key| {
                ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, b"cur://dynamodb")
            })
            .collect();
        let source_links: Vec<_> = keys
            .iter()
            .map(|key| (key, b"cur://dynamodb" as &[u8]))
            .collect();
        let finding_resources: Vec<_> = findings
            .iter()
            .copied()
            .zip(keys.iter())
            .map(|(finding, key)| FindingResourceBinding::new(finding, key))
            .collect();
        let input = SectionInput {
            id,
            status: SectionStatus::Complete,
            findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: u32::try_from(findings.len()).map_err(|_| FactError::AllocationFailed)?,
                observed: u32::try_from(findings.len()).map_err(|_| FactError::AllocationFailed)?,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        };
        if replace {
            builder.replace_section_with_finding_resources(input, &finding_resources)?;
        } else {
            builder.add_section_with_finding_resources(input, &finding_resources)?;
        }
        Ok(())
    }

    pub(super) fn view_for<'a>(
        findings: &'a [&'a Finding],
        keys: &'a [ResourceKey],
    ) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
        let mut builder = ViewBuilder::new();
        put_section(&mut builder, "dynamodb-waste", findings, keys, false)?;
        Ok(builder.finish())
    }

    pub(super) fn shared_resource_view_for<'a>(
        findings: &'a [&'a Finding],
        key: &'a ResourceKey,
    ) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
        let coverage = [ResourceCoverageEvidence::new(
            key,
            Eligibility::Eligible,
            true,
            b"cur://dynamodb",
        )];
        let source_links = [(key, b"cur://dynamodb" as &[u8])];
        let bindings: Vec<_> = findings
            .iter()
            .map(|finding| FindingResourceBinding::new(finding, key))
            .collect();
        let mut builder = ViewBuilder::new();
        builder.add_section_with_finding_resources(
            SectionInput {
                id: "dynamodb-waste",
                status: SectionStatus::Complete,
                findings,
                eligible_resources: ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &source_links,
                scope_explanations: &[],
                observed_at_ms: 1_735_689_600_000,
            },
            &bindings,
        )?;
        Ok(builder.finish())
    }

    /// Drive the full public path: pure assessment -> view findings ->
    /// `project_savings_csv` -> the existing savings CSV consumer.
    pub(super) fn project(
        input: DynamoDbInput,
        rate: Option<i128>,
        cost_consent: bool,
    ) -> Result<String, String> {
        project_with_currency(input, rate, cost_consent, "USD")
    }

    pub(super) fn project_with_currency(
        input: DynamoDbInput,
        rate: Option<i128>,
        cost_consent: bool,
        currency: &str,
    ) -> Result<String, String> {
        project_with_billing_period(input, rate, cost_consent, currency, BillingPeriod::Monthly)
    }

    pub(super) fn project_with_billing_period(
        input: DynamoDbInput,
        rate: Option<i128>,
        cost_consent: bool,
        currency: &str,
        billing_period: BillingPeriod,
    ) -> Result<String, String> {
        let expected_check = input.check;
        let expected_subject = input.binding.resource.id.as_str().to_string();
        let expected_evidence = input.binding.evidence_reference;
        let expected_period = input.binding.period;
        let resource_key = input.binding.resource.clone();
        let finding = dynamo_finding_for_input(&input).map_err(|error| error.to_string())?;
        let keys = [resource_key];
        let findings = [&finding];
        let view = view_for(&findings, &keys).map_err(|error| error.to_string())?;
        let accounts: [AccountId; 0] = [];
        let resources: [inventory_core::inventory::ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let mut policy = RedactionPolicy::new(&accounts, &resources, &contacts);
        if cost_consent {
            policy = policy.with_cost_consent();
        }
        let safe = share_view(&view, &policy).map_err(|error| error.to_string())?;
        let (assessment, csv) = assess_and_project_savings_csv(
            &view,
            &safe,
            &request(
                vec![input],
                rate.map_or_else(DynamoDbRates::unresolved, DynamoDbRates::resolved),
            ),
            currency,
            billing_period,
        )
        .map_err(|error| error.to_string())?;
        let recommendations = current_recommendations(&view, &assessment);
        if recommendations.len() != 1 {
            return Err(format!(
                "expected one recommendation, got {}",
                recommendations.len()
            ));
        }
        let recommendation = &recommendations[0];
        if recommendation.check != expected_check
            || recommendation.subject_id() != expected_subject.as_str()
            || recommendation.evidence_reference() != expected_evidence
            || recommendation.evidence_period() != expected_period
        {
            return Err("recommendation identity mismatch".to_string());
        }
        Ok(csv)
    }

    fn project_premium(
        subject: &str,
        excess_units: i128,
        rate: Option<i128>,
        cost_consent: bool,
    ) -> Result<String, String> {
        project(premium_input(subject, excess_units), rate, cost_consent)
    }

    #[test]
    fn non_usd_label_is_rejected_and_usd_projection_recovers() {
        let input = billing_input("tbl-0abc1234", 50);
        let foreign = consumer::project_with_currency(input.clone(), Some(1), true, "EUR");
        assert!(foreign.is_err());
        assert!(foreign.unwrap_err().contains("three-letter uppercase code"));

        let recovered = consumer::project_with_currency(input, Some(1), true, "USD")
            .expect("USD amount labels correctly after rejected foreign currency");
        assert!(recovered.contains(",0.000050,USD,monthly,known"));
        assert!(!recovered.contains(",EUR,"));
    }

    #[test]
    fn priced_premium_projects_a_known_savings_row() {
        let csv =
            project_premium("tbl-0abc1234", 2, Some(1), true).expect("priced subject projects");
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,0.002880,USD,monthly,known\r\n")
        );
    }

    #[test]
    fn amount_is_withheld_and_coverage_unknown_without_cost_consent() {
        let csv =
            project_premium("tbl-0abc1234", 2, Some(1), false).expect("projection without consent");
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
        assert!(!csv.contains(",0,"));
    }

    #[test]
    fn rejected_subject_projects_nothing_and_recovery_projects_again() {
        let rejected = project_premium("tbl-0abc1234", 2, None, true);
        assert!(rejected.is_err());
        let recovered =
            project_premium("tbl-0abc1234", 2, Some(1), true).expect("recovered projection");
        assert!(recovered.contains("0.002880"));
        assert!(!recovered.contains(",0,"));
    }

    #[test]
    fn unpriced_consumer_results_keep_id_evidence_and_explicit_reasons() {
        let resource_key = dynamo_resource("tbl-0abc1234").expect("resource key");
        let finding = dynamo_finding_version(
            CheckId::ProvisionedVsOnDemand.as_str().as_bytes(),
            b"1",
            "tbl-0abc1234",
            b"cur://dynamodb",
            AmountBasis::Gross {
                usd_micros: 10_000_000,
            },
            24,
            18,
        )
        .expect("finding");
        let keys = [resource_key];
        let findings = [&finding];
        let view = view_for(&findings, &keys).expect("view");
        let assessment = assess_dynamodb(
            &view,
            &request(
                vec![DynamoDbInput {
                    binding: dynamo_binding(
                        CheckId::ProvisionedVsOnDemand,
                        "tbl-0abc1234",
                        "cur://dynamodb",
                        24,
                        18,
                    ),
                    check: CheckId::ProvisionedVsOnDemand,
                    evidence: DynamoDbEvidence {
                        billing_quantity_observed: true,
                        costs_observed: false,
                        ..billing_ev(50)
                    },
                }],
                DynamoDbRates::resolved(1),
            ),
        );
        let recommendations = current_recommendations(&view, &assessment);
        assert_eq!(recommendations.len(), 1);
        let recommendation = &recommendations[0];
        assert_eq!(recommendation.subject_id(), "tbl-0abc1234");
        assert_eq!(recommendation.check, CheckId::ProvisionedVsOnDemand);
        assert_eq!(
            recommendation.evidence_reference(),
            EvidenceReference::from_bytes([24; 32])
        );
        assert_eq!(recommendation.evidence_period(), 18);
        assert_eq!(
            recommendation.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingCosts,
            }
        );
        assert_eq!(recommendation.priced_monthly_savings_micros(), None);
        assert!(
            savings_input(
                &view,
                &assessment,
                recommendation,
                None,
                "USD",
                BillingPeriod::Monthly,
            )
            .expect("unpriced subject is not an error")
            .is_none()
        );
        // Active counterexample: on-demand costlier — no recommendation at all.
        let active = assess_dynamodb(
            &view,
            &request(
                vec![DynamoDbInput {
                    binding: dynamo_binding(
                        CheckId::ProvisionedVsOnDemand,
                        "tbl-0abc1234",
                        "cur://dynamodb",
                        24,
                        18,
                    ),
                    check: CheckId::ProvisionedVsOnDemand,
                    evidence: DynamoDbEvidence {
                        billing_quantity_observed: true,
                        provisioned_request_units: 1_000_000,
                        on_demand_request_units: 1_000_000,
                        provisioned_rate_micros_per_request: 1,
                        on_demand_rate_micros_per_request: 2,
                        costs_observed: true,
                        ..deployed_ev()
                    },
                }],
                DynamoDbRates::resolved(1),
            ),
        );
        assert!(current_recommendations(&view, &active).is_empty());
    }
}

include!("consumer_recovery.rs");
