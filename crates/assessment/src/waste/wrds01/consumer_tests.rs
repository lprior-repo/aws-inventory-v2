#[cfg(test)]
pub(crate) mod consumer {
    use super::super::*;
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        FactError, Finding, ReasonCode,
    };
    use crate::evidence::view::{
        AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
        ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
    };
    use crate::report::csv::savings::{
        BillingPeriod, SAVINGS_CSV_HEADER, SavingsInputError, UNKNOWN_SAVINGS_COVERAGE,
        encode_savings_csv,
    };
    use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
    use proptest::prelude::*;

    fn rds_finding(
        rule_id: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_byte: u8,
        period: u64,
    ) -> Result<Finding, FactError> {
        rds_finding_version(rule_id, b"1", subject, source, basis, evidence_byte, period)
    }

    pub(crate) fn rds_finding_version(
        rule_id: &[u8],
        rule_version: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_byte: u8,
        period: u64,
    ) -> Result<Finding, FactError> {
        rds_finding_with_reference(
            rule_id,
            rule_version,
            subject,
            source,
            basis,
            EvidenceReference::from_bytes([evidence_byte; 32]),
            period,
        )
    }

    pub(crate) fn rds_finding_for_input(input: &RdsInput) -> Result<Finding, FactError> {
        rds_finding_with_reference(
            input.check.as_str().as_bytes(),
            b"1",
            input.binding.resource.id.as_str(),
            input.binding.source.as_bytes(),
            rds_test_basis(input.check),
            input.binding.evidence_reference,
            input.binding.period,
        )
    }

    fn rds_finding_with_reference(
        rule_id: &[u8],
        rule_version: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_reference: EvidenceReference,
        period: u64,
    ) -> Result<Finding, FactError> {
        let scope = b"aws/123456789012";
        let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, scope)?,
            coverage_class: if basis == AmountBasis::Absent {
                CoverageClass::NoCoverage
            } else {
                CoverageClass::Fresh
            },
            reason_code: if basis == AmountBasis::Absent {
                ReasonCode::FieldAbsent
            } else {
                ReasonCode::None
            },
            observed_at_ms: 1_735_689_600_000,
            confidence_permille: 1000,
            amount_basis: basis,
        })?;
        Finding::new(&crate::evidence::fact::FindingInput {
            rule_id,
            rule_version,
            subject_key: subject.as_bytes(),
            evidence_source: source,
            evidence_reference,
            period,
            envelope,
        })
    }

    fn put_section<'a>(
        builder: &mut ViewBuilder<'a>,
        id: &'a str,
        findings: &[&'a Finding],
        keys: &'a [ResourceKey],
        replace: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let unique_keys: Vec<_> = keys
            .iter()
            .enumerate()
            .filter(|(index, key)| !keys[..*index].contains(key))
            .map(|(_, key)| key)
            .collect();
        let coverage: Vec<ResourceCoverageEvidence> = unique_keys
            .iter()
            .map(|key| {
                ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, b"cur://rds")
            })
            .collect();
        let source_links: Vec<_> = unique_keys
            .iter()
            .map(|key| (*key, b"cur://rds" as &[u8]))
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
                eligible: u32::try_from(unique_keys.len())
                    .map_err(|_| FactError::AllocationFailed)?,
                observed: u32::try_from(unique_keys.len())
                    .map_err(|_| FactError::AllocationFailed)?,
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

    pub(crate) fn view_for<'a>(
        findings: &'a [&'a Finding],
        keys: &'a [ResourceKey],
    ) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
        let mut builder = ViewBuilder::new();
        put_section(&mut builder, "rds-waste", findings, keys, false)?;
        Ok(builder.finish())
    }

    fn safe_report_with_consent<'view, 'data>(
        view: &'view AssessmentView<'data>,
        cost_consent: bool,
    ) -> Result<ShareSafeReport<'data>, Box<dyn std::error::Error>> {
        let accounts: [AccountId; 0] = [];
        let resources: [ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let mut policy = RedactionPolicy::new(&accounts, &resources, &contacts);
        if cost_consent {
            policy = policy.with_cost_consent();
        }
        Ok(share_view(view, &policy)?)
    }

    fn consume_assessment(
        view: &AssessmentView<'_>,
        assessment: &RdsAssessment,
        cost_consent: bool,
    ) -> Result<String, String> {
        let recommendations = recommendations(view, assessment);
        assert_eq!(recommendations, current_recommendations(view, assessment));
        let mut inputs = Vec::with_capacity(recommendations.len());
        let amount_texts: Vec<_> = recommendations.iter().map(priced_amount_text).collect();
        for (recommendation, amount_text) in recommendations.iter().zip(&amount_texts) {
            if let Some(input) = savings_input(
                view,
                assessment,
                recommendation,
                amount_text.as_deref(),
                "USD",
                BillingPeriod::Monthly,
            )
            .map_err(|error| error.to_string())?
            {
                inputs.push(input);
            }
        }
        let safe =
            safe_report_with_consent(view, cost_consent).map_err(|error| error.to_string())?;
        encode_savings_csv(view, &safe, &inputs).map_err(|error| error.to_string())
    }

    fn priced_rates(subject: &str, rate: Option<i128>) -> RdsRates {
        if rate.is_none() {
            return RdsRates::unresolved();
        }
        let resource = rds_resource("AWS::RDS::DBInstance", subject).expect("resource key");
        let dimensions = [
            ("instanceType", "db.m6g.large"),
            ("regionCode", "us-east-1"),
        ];
        let bytes = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"SKU-RDS":{"sku":"SKU-RDS","productFamily":"Database Instance","attributes":{"instanceType":"db.m6g.large","regionCode":"us-east-1"}},"SKU-RDS-ALT":{"sku":"SKU-RDS-ALT","productFamily":"Database Instance","attributes":{"instanceType":"db.m6g.medium","regionCode":"us-east-1"}}},"terms":{"OnDemand":{"SKU-RDS":{"SKU-RDS.term":{"sku":"SKU-RDS","offerTermCode":"term","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"SKU-RDS.term.hourly":{"rateCode":"SKU-RDS.term.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.096"}}}}},"SKU-RDS-ALT":{"SKU-RDS-ALT.term":{"sku":"SKU-RDS-ALT","offerTermCode":"term","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"SKU-RDS-ALT.term.hourly":{"rateCode":"SKU-RDS-ALT.term.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.05"}}}}}}}}"#;
        let index = crate::prices::p02::ingest_offer_file(
            inventory_fleet_core::Partition::Aws,
            inventory_core::inventory::Region::parse("us-east-1").expect("region"),
            bytes,
        )
        .expect("current test price list");
        let at = crate::prices::p02::PriceInstant::parse("2026-03-01T00:00:00Z").expect("instant");
        let next_rate = RdsRates::from_price_index(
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
        .expect("bound test rate");
        assert_eq!(next_rate.rate_per_unit, Some(69_120_000));
        assert_eq!(next_rate.alternative_rate_per_unit, Some(36_000_000));
        next_rate
    }

    fn project_savings(
        check: CheckId,
        kind: &str,
        subject: &str,
        quantity: i128,
        rate: Option<i128>,
        cost_consent: bool,
    ) -> Result<String, String> {
        project_savings_with_input_subject(
            check,
            kind,
            subject,
            subject,
            quantity,
            rate,
            cost_consent,
        )
    }

    fn project_savings_with_input_subject(
        check: CheckId,
        kind: &str,
        subject: &str,
        input_subject: &str,
        quantity: i128,
        rate: Option<i128>,
        cost_consent: bool,
    ) -> Result<String, String> {
        let resource_key = rds_resource(kind, subject).map_err(|error| error.to_string())?;
        let resource_finding = rds_finding(
            check.as_str().as_bytes(),
            subject,
            b"cur://rds",
            rds_test_basis(check),
            23,
            17,
        )
        .map_err(|error| error.to_string())?;
        let keys = [resource_key.clone()];
        let findings = [&resource_finding];
        let view = view_for(&findings, &keys).map_err(|error| error.to_string())?;
        let mut input = match check {
            CheckId::ZeroConnectionInstance => zero_connection_input(input_subject, quantity),
            CheckId::LowCpuMemoryHeadroom => low_cpu_input(input_subject, quantity),
        };
        input.binding = rds_binding(check, kind, input_subject, "cur://rds", 23, 17);
        let rates = priced_rates(input_subject, rate);
        let assessment = assess_rds(&view, &request(vec![input], rates));
        let expected_savings = if input_subject == subject && rate.is_some() && quantity == 1 {
            match check {
                CheckId::ZeroConnectionInstance => 69_120_000,
                CheckId::LowCpuMemoryHeadroom => 33_120_000,
            }
        } else {
            0
        };
        assert_eq!(assessment.priced_total_monthly_savings(), expected_savings);
        if input_subject != subject {
            let expected_resource =
                rds_resource(kind, input_subject).map_err(|error| error.to_string())?;
            if assessment.items().len() != 1
                || assessment.items()[0].binding.resource != expected_resource
                || assessment.items()[0].classification
                    != Classification::NotAssessed(NotAssessedReason::InvalidBinding)
                || !assessment.publication().is_empty()
            {
                return Err("mismatched subject reached publication".to_string());
            }
            return consume_assessment(&view, &assessment, cost_consent);
        }
        let recommendations = recommendations(&view, &assessment);
        if recommendations.len() != 1 {
            return Err("expected exactly one current recommendation".to_string());
        }
        let recommendation = &recommendations[0];
        if recommendation.check != check || recommendation.subject_id() != subject {
            return Err("recommendation identity did not match evidence".to_string());
        }
        let expected_outcome = if expected_savings > 0 {
            SavingsOutcome::Priced {
                monthly_savings_micros: expected_savings,
            }
        } else {
            SavingsOutcome::NotPriced {
                reason: if quantity != 1 {
                    NotAssessedReason::InvalidQuantity
                } else {
                    NotAssessedReason::MissingRate
                },
            }
        };
        if recommendation.outcome != expected_outcome {
            return Err("recommendation outcome did not match pricing evidence".to_string());
        }
        consume_assessment(&view, &assessment, cost_consent)
    }

    #[test]
    fn priced_subject_projects_a_known_savings_row() {
        let csv = project_savings(
            CheckId::ZeroConnectionInstance,
            "AWS::RDS::DBInstance",
            "db-0abc1234",
            1,
            Some(1),
            true,
        )
        .expect("priced subject projects");
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,69.120000,USD,monthly,known\r\n")
        );
    }

    #[test]
    fn low_cpu_projects_its_own_known_savings_row() {
        let csv = project_savings(
            CheckId::LowCpuMemoryHeadroom,
            "AWS::RDS::DBInstance",
            "db-0abc1234",
            1,
            Some(1),
            true,
        )
        .expect("priced cluster projects");
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,33.120000,USD,monthly,known\r\n")
        );
    }

    #[test]
    fn amount_is_withheld_and_coverage_unknown_without_cost_consent() {
        let csv = project_savings(
            CheckId::ZeroConnectionInstance,
            "AWS::RDS::DBInstance",
            "db-0abc1234",
            1,
            Some(1),
            false,
        )
        .expect("projection without consent");
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
        assert!(!csv.contains(",0,"));
    }

    #[test]
    fn rejected_subject_projects_nothing_and_recovery_projects_again() {
        let accepted = project_savings(
            CheckId::ZeroConnectionInstance,
            "AWS::RDS::DBInstance",
            "db-0abc1234",
            1,
            Some(1),
            true,
        )
        .expect("accepted report projection");
        assert_eq!(
            accepted,
            format!("{SAVINGS_CSV_HEADER}123456789012,69.120000,USD,monthly,known\r\n")
        );
        let rejected = project_savings(
            CheckId::ZeroConnectionInstance,
            "AWS::RDS::DBInstance",
            "db-0abc1234",
            1,
            None,
            true,
        )
        .expect("unpriced subject projection");
        assert_eq!(rejected, SAVINGS_CSV_HEADER);
        let mismatched_subject = project_savings_with_input_subject(
            CheckId::ZeroConnectionInstance,
            "AWS::RDS::DBInstance",
            "db-0abc1234",
            "db-0abc9999",
            1,
            Some(1),
            true,
        )
        .expect("mismatched subject is not published");
        assert_eq!(mismatched_subject, SAVINGS_CSV_HEADER);
        let recovered = project_savings(
            CheckId::ZeroConnectionInstance,
            "AWS::RDS::DBInstance",
            "db-0abc1234",
            1,
            Some(1),
            true,
        )
        .expect("recovered projection");
        assert_eq!(recovered, accepted);
        assert!(!recovered.contains(",0,"));
    }

    #[test]
    fn rejection_after_valid_evidence_through_csv_consumer_then_recovery() {
        let subject = "db-0abc1234";
        let key = rds_resource("AWS::RDS::DBInstance", subject).expect("resource key");
        let finding = rds_finding(
            CheckId::ZeroConnectionInstance.as_str().as_bytes(),
            subject,
            b"cur://rds",
            rds_test_basis(CheckId::ZeroConnectionInstance),
            23,
            17,
        )
        .expect("finding");
        let keys = [key.clone()];
        let findings = [&finding];
        let view = view_for(&findings, &keys).expect("view");
        let input = zero_connection_input(subject, 1);
        let priced = priced_rates(subject, Some(1));
        let accepted = assess_rds(&view, &request(vec![input.clone()], priced.clone()));
        let accepted_csv = consume_assessment(&view, &accepted, true).expect("priced consumer");
        assert!(accepted_csv.contains(",69.120000,USD,monthly,known\r\n"));

        let mut active_input = input.clone();
        active_input.evidence.connections = 3;
        let active = assess_rds(&view, &request(vec![active_input], priced.clone()));
        assert!(current_recommendations(&view, &active).is_empty());
        let rejected_csv = consume_assessment(&view, &active, true).expect("rejected consumer");
        assert_eq!(rejected_csv, SAVINGS_CSV_HEADER);

        let recovered = assess_rds(&view, &request(vec![input], priced));
        let recovered_csv = consume_assessment(&view, &recovered, true).expect("recovery consumer");
        assert_eq!(recovered_csv, accepted_csv);
    }

    #[test]
    fn low_cpu_rejection_after_valid_evidence_through_csv_then_recovery() {
        let subject = "db-0abc1234";
        let key = rds_resource("AWS::RDS::DBInstance", subject).expect("resource key");
        let finding = rds_finding(
            CheckId::LowCpuMemoryHeadroom.as_str().as_bytes(),
            subject,
            b"cur://rds",
            rds_test_basis(CheckId::LowCpuMemoryHeadroom),
            24,
            18,
        )
        .expect("finding");
        let keys = [key.clone()];
        let findings = [&finding];
        let view = view_for(&findings, &keys).expect("view");
        let input = low_cpu_input(subject, 1);
        let priced = priced_rates(subject, Some(1));
        let accepted = assess_rds(&view, &request(vec![input.clone()], priced.clone()));
        let accepted_csv = consume_assessment(&view, &accepted, true).expect("priced consumer");
        assert!(accepted_csv.contains(",33.120000,USD,monthly,known\r\n"));

        let mut unavailable = input.clone();
        unavailable.evidence.memory_observed = false;
        let rejected = assess_rds(&view, &request(vec![unavailable], priced.clone()));
        assert_eq!(rejected.priced_total_monthly_savings(), 0);
        let recommendations = current_recommendations(&view, &rejected);
        assert_eq!(recommendations.len(), 1);
        assert_eq!(recommendations[0].check, CheckId::LowCpuMemoryHeadroom);
        assert_eq!(
            recommendations[0].outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingObservation
            }
        );
        assert_eq!(
            consume_assessment(&view, &rejected, true).expect("rejected consumer"),
            SAVINGS_CSV_HEADER
        );

        let mut high_memory = input.clone();
        high_memory.evidence.memory_p95_used_pct = 26;
        let high_memory_rejected = assess_rds(&view, &request(vec![high_memory], priced.clone()));
        assert_eq!(high_memory_rejected.priced_total_monthly_savings(), 0);
        assert!(high_memory_rejected.publication().is_empty());
        assert!(current_recommendations(&view, &high_memory_rejected).is_empty());
        assert_eq!(
            consume_assessment(&view, &high_memory_rejected, true).expect("high-memory consumer"),
            SAVINGS_CSV_HEADER
        );

        let recovered = assess_rds(&view, &request(vec![input], priced));
        assert_eq!(
            consume_assessment(&view, &recovered, true).expect("recovery consumer"),
            accepted_csv
        );
    }

    #[test]
    fn overlapping_priced_signals_publish_one_instance_month() {
        let subject = "db-0abc1234";
        let key = rds_resource("AWS::RDS::DBInstance", subject).expect("resource key");
        let zero_finding = rds_finding(
            CheckId::ZeroConnectionInstance.as_str().as_bytes(),
            subject,
            b"cur://rds",
            rds_test_basis(CheckId::ZeroConnectionInstance),
            23,
            17,
        )
        .expect("zero finding");
        let low_finding = rds_finding(
            CheckId::LowCpuMemoryHeadroom.as_str().as_bytes(),
            subject,
            b"cur://rds",
            rds_test_basis(CheckId::LowCpuMemoryHeadroom),
            24,
            18,
        )
        .expect("low finding");
        let keys = [key.clone(), key.clone()];
        let findings = [&zero_finding, &low_finding];
        let view = view_for(&findings, &keys).expect("view");
        let mut zero_input = zero_connection_input(subject, 1);
        let mut low_input = low_cpu_input(subject, 1);
        low_input.evidence.connections = 0;
        zero_input.evidence = low_input.evidence;
        let assessment = assess_rds(
            &view,
            &request(vec![zero_input, low_input], priced_rates(subject, Some(1))),
        );
        assert_eq!(assessment.items().len(), 2);
        assert!(
            assessment
                .items()
                .iter()
                .all(|result| matches!(result.classification, Classification::Priced { .. }))
        );
        assert_eq!(assessment.priced_total_monthly_savings(), 69_120_000);
        assert_eq!(assessment.publication().len(), 1);
        assert_eq!(
            assessment.publication()[0].check,
            CheckId::ZeroConnectionInstance
        );
        let recommendations = current_recommendations(&view, &assessment);
        assert_eq!(recommendations.len(), 1);
        assert_eq!(recommendations[0].check, CheckId::ZeroConnectionInstance);
        assert_eq!(
            consume_assessment(&view, &assessment, true).expect("overlap consumer"),
            format!("{SAVINGS_CSV_HEADER}123456789012,69.120000,USD,monthly,known\r\n")
        );
        let duplicate = SavingsRecommendation {
            check: CheckId::LowCpuMemoryHeadroom,
            finding: finding_for_result(&view, &assessment.items()[1]).expect("low result"),
            outcome: SavingsOutcome::Priced {
                monthly_savings_micros: 33_120_000,
            },
        };
        assert!(
            savings_input(
                &view,
                &assessment,
                &duplicate,
                Some("33.120000"),
                "USD",
                BillingPeriod::Monthly,
            )
            .is_err()
        );
    }

    proptest::proptest! {
        #![proptest_config(proptest::test_runner::Config {
            cases: 16,
            rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1_0D_5E_01),
            ..proptest::test_runner::Config::default()
        })]

        #[test]
        fn only_one_instance_month_is_published_for_both_rds_ids(quantity in 0i128..=2) {
            for (check, expected_id) in [
                (CheckId::ZeroConnectionInstance, "rds.zero_connection_instance"),
                (CheckId::LowCpuMemoryHeadroom, "rds.low_cpu_memory_headroom"),
            ] {
                prop_assert_eq!(check.as_str(), expected_id);
                let subject = match check {
                    CheckId::ZeroConnectionInstance => "db-0abc1201",
                    CheckId::LowCpuMemoryHeadroom => "db-0abc1202",
                };
                let csv = project_savings(
                    check,
                    "AWS::RDS::DBInstance",
                    subject,
                    quantity,
                    Some(1),
                    true,
                ).map_err(proptest::test_runner::TestCaseError::fail)?;
                let expected = match (check, quantity) {
                    (CheckId::ZeroConnectionInstance, 1) => {
                        format!("{SAVINGS_CSV_HEADER}123456789012,69.120000,USD,monthly,known\r\n")
                    }
                    (CheckId::LowCpuMemoryHeadroom, 1) => {
                        format!("{SAVINGS_CSV_HEADER}123456789012,33.120000,USD,monthly,known\r\n")
                    }
                    _ => SAVINGS_CSV_HEADER.to_owned(),
                };
                prop_assert_eq!(csv, expected);
            }
        }
    }

    #[test]
    fn unpriced_consumer_results_keep_id_evidence_and_explicit_reasons() {
        let volume_key =
            rds_resource("AWS::RDS::DBInstance", "db-0abc1234").expect("volume resource key");
        let volume_finding = rds_finding(
            CheckId::ZeroConnectionInstance.as_str().as_bytes(),
            "db-0abc1234",
            b"cur://rds",
            rds_test_basis(CheckId::ZeroConnectionInstance),
            23,
            17,
        )
        .expect("volume finding");
        let volume_keys = [volume_key];
        let volume_findings = [&volume_finding];
        let volume_view = view_for(&volume_findings, &volume_keys).expect("volume view");
        let volume_assessment = assess_rds(
            &volume_view,
            &request(
                vec![RdsInput {
                    binding: rds_binding(
                        CheckId::ZeroConnectionInstance,
                        "AWS::RDS::DBInstance",
                        "db-0abc1234",
                        "cur://rds",
                        23,
                        17,
                    ),
                    check: CheckId::ZeroConnectionInstance,
                    evidence: unobserved_zero_connection_ev(10, 0),
                }],
                RdsRates::unresolved(),
            ),
        );
        let volume_recommendations = current_recommendations(&volume_view, &volume_assessment);
        assert_eq!(volume_recommendations.len(), 1);
        let volume = &volume_recommendations[0];
        assert_eq!(volume.subject_id(), "db-0abc1234");
        assert_eq!(volume.check, CheckId::ZeroConnectionInstance);
        assert_eq!(
            volume.evidence_reference(),
            EvidenceReference::from_bytes([23; 32])
        );
        assert_eq!(volume.evidence_period(), 17);
        assert_eq!(
            volume.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingObservation,
            }
        );
        assert_eq!(volume.priced_monthly_savings_micros(), None);
        assert!(
            savings_input(
                &volume_view,
                &volume_assessment,
                volume,
                None,
                "USD",
                BillingPeriod::Monthly,
            )
            .expect("unpriced volume is not an error")
            .is_none()
        );

        let cluster_key =
            rds_resource("AWS::RDS::DBInstance", "db-0abc1234").expect("cluster resource key");
        let cluster_finding = rds_finding(
            CheckId::LowCpuMemoryHeadroom.as_str().as_bytes(),
            "db-0abc1234",
            b"cur://rds",
            rds_test_basis(CheckId::LowCpuMemoryHeadroom),
            24,
            18,
        )
        .expect("cluster finding");
        let cluster_keys = [cluster_key];
        let cluster_findings = [&cluster_finding];
        let cluster_view = view_for(&cluster_findings, &cluster_keys).expect("cluster view");
        let cluster_assessment = assess_rds(
            &cluster_view,
            &request(
                vec![RdsInput {
                    binding: rds_binding(
                        CheckId::LowCpuMemoryHeadroom,
                        "AWS::RDS::DBInstance",
                        "db-0abc1234",
                        "cur://rds",
                        24,
                        18,
                    ),
                    check: CheckId::LowCpuMemoryHeadroom,
                    evidence: unobserved_low_cpu_ev(24, 0),
                }],
                RdsRates::resolved_with_alternative(2, 1),
            ),
        );
        let cluster_recommendations = current_recommendations(&cluster_view, &cluster_assessment);
        assert_eq!(cluster_recommendations.len(), 1);
        let cluster = &cluster_recommendations[0];
        assert_eq!(cluster.subject_id(), "db-0abc1234");
        assert_eq!(cluster.check, CheckId::LowCpuMemoryHeadroom);
        assert_eq!(
            cluster.evidence_reference(),
            EvidenceReference::from_bytes([24; 32])
        );
        assert_eq!(cluster.evidence_period(), 18);
        assert_eq!(
            cluster.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingObservation,
            }
        );
        assert!(
            savings_input(
                &cluster_view,
                &cluster_assessment,
                cluster,
                None,
                "USD",
                BillingPeriod::Monthly,
            )
            .expect("unpriced cluster is not an error")
            .is_none()
        );

        let active = assess_rds(
            &volume_view,
            &request(
                vec![RdsInput {
                    binding: rds_binding(
                        CheckId::ZeroConnectionInstance,
                        "AWS::RDS::DBInstance",
                        "db-0abc1234",
                        "cur://rds",
                        23,
                        17,
                    ),
                    check: CheckId::ZeroConnectionInstance,
                    evidence: zero_connection_ev(3, 1, 45),
                }],
                RdsRates::resolved(1),
            ),
        );
        assert!(current_recommendations(&volume_view, &active).is_empty());
    }

    include!("consumer_security.rs");
}
