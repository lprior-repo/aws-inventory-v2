use super::*;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, ReasonCode, StableId,
};
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use crate::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsInputError, UNKNOWN_SAVINGS_COVERAGE,
    encode_savings_csv,
};
use crate::waste::test_fixtures::{resource_key, safe_report_with_consent};
use inventory_core::inventory::{AccountId, ResourceKey};
use proptest::prelude::*;

fn table_ev(
    observations_available: bool,
    capacity_unit_hours: i128,
    age_days: i128,
) -> DynamoDbEvidence {
    DynamoDbEvidence {
        resource_kind: ResourceKind::Table,
        billing_mode: BillingMode::ProvisionedOnly,
        observations_available,
        lookback_hours: Some(336),
        observed_read_units: Some(0),
        table_read_units: None,
        age_days,
        read_capacity_unit_hours: Some(capacity_unit_hours),
        write_capacity_unit_hours: None,
        index_identity: None,
        deployed_resource_digest: Some([1; 32]),
    }
}

fn index_ev(
    observations_available: bool,
    index_read_units: i128,
    table_read_units: i128,
    age_days: i128,
) -> DynamoDbEvidence {
    DynamoDbEvidence {
        resource_kind: ResourceKind::SecondaryIndex,
        billing_mode: BillingMode::ProvisionedOnly,
        observations_available,
        lookback_hours: Some(336),
        observed_read_units: Some(index_read_units),
        table_read_units: Some(table_read_units),
        age_days,
        read_capacity_unit_hours: Some(200),
        write_capacity_unit_hours: None,
        index_identity: Some(*blake3::hash(b"wdynamodb01/gsi/default").as_bytes()),
        deployed_resource_digest: Some([1; 32]),
    }
}

fn table_input(subject: &str, quantity: i128) -> DynamoDbInput {
    let mut evidence = table_ev(true, quantity, 45);
    let binding = dynamodb_binding(
        CheckId::IdleProvisionedTable,
        "AWS::DynamoDB::Table",
        subject,
        "cur://dynamodb",
        19,
        &mut evidence,
    );
    DynamoDbInput {
        binding,
        check: CheckId::IdleProvisionedTable,
        evidence,
    }
}

fn index_input(subject: &str, quantity: i128) -> DynamoDbInput {
    index_input_named(subject, quantity, "default")
}

fn index_identity(table_id: &str, index_name: &str) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/wdynamodb01/gsi/v1\0");
    hasher.update(table_id.as_bytes());
    hasher.update(&[0]);
    hasher.update(index_name.as_bytes());
    *hasher.finalize().as_bytes()
}

fn index_input_named(subject: &str, quantity: i128, index_name: &str) -> DynamoDbInput {
    let mut evidence = index_ev(true, 0, 1, 45);
    evidence.read_capacity_unit_hours = Some(quantity);
    evidence.index_identity = Some(index_identity(subject, index_name));
    let binding = dynamodb_binding(
        CheckId::UnusedSecondaryIndex,
        "AWS::DynamoDB::Table",
        subject,
        "cur://dynamodb",
        20,
        &mut evidence,
    );
    DynamoDbInput {
        binding,
        check: CheckId::UnusedSecondaryIndex,
        evidence,
    }
}

fn at<T>(values: &[T], index: usize) -> &T {
    match values.get(index) {
        Some(value) => value,
        None => panic!("missing test value at index {index}"),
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
    let findings = authoritative
        .iter()
        .map(|input| match consumer::dynamodb_finding_for_input(input) {
            Ok(finding) => finding,
            Err(_) => panic!("valid authoritative finding"),
        })
        .collect::<Vec<_>>();
    let keys = authoritative
        .iter()
        .map(|input| input.binding.resource.clone())
        .collect::<Vec<_>>();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let view = match consumer::view_for(&finding_refs, &keys) {
        Ok(view) => view,
        Err(_) => panic!("valid authoritative view"),
    };
    assess_dynamodb(&view, request)
}

fn assess_authoritative(request: &DynamoDbRequest) -> DynamoDbAssessment {
    assess_against(request, &request.inputs)
}

fn dynamodb_binding(
    check: CheckId,
    kind: &str,
    subject: &str,
    source: &str,
    period: u64,
    evidence: &mut DynamoDbEvidence,
) -> DynamoDbBinding {
    let resource = match resource_key(kind, subject) {
        Ok(resource) => resource,
        Err(_) => panic!("valid dynamodb resource"),
    };
    evidence.deployed_resource_digest = Some(*resource.digest().as_bytes());
    let evidence_reference = match evidence_reference(
        evidence,
        &resource,
        b"aws/123456789012",
        source.as_bytes(),
        period,
    ) {
        Some(reference) => reference,
        None => panic!("DynamoDB evidence binds to deployed resource"),
    };
    let finding_subject = subject;
    let stable_id = match consumer::dynamodb_finding_with_reference(
        check.as_str().as_bytes(),
        finding_subject,
        source.as_bytes(),
        AmountBasis::Gross { usd_micros: 1 },
        evidence_reference,
        period,
    ) {
        Ok(identity) => identity.stable_id(),
        Err(_) => panic!("valid dynamodb stable identity"),
    };
    DynamoDbBinding {
        resource,
        source: source.to_string(),
        scope: b"aws/123456789012".to_vec(),
        stable_id,
        evidence_reference,
        period,
        index_identity: evidence.index_identity,
    }
}

#[cfg(test)]
mod consumer {
    use super::*;
    use crate::waste::test_fixtures::safe_report_with_consent;
    use crate::waste::wdynamodb01::consumer::DynamoDbCapacityQuoteSelector;

    pub(super) fn dynamodb_finding_with_reference(
        rule_id: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_reference: EvidenceReference,
        period: u64,
    ) -> Result<Finding, FactError> {
        crate::waste::test_fixtures::finding_with_reference(
            rule_id,
            b"1",
            subject,
            source,
            basis,
            evidence_reference,
            period,
        )
    }

    pub(super) fn dynamodb_finding_for_input(input: &DynamoDbInput) -> Result<Finding, FactError> {
        dynamodb_finding_with_reference(
            input.check.as_str().as_bytes(),
            input.binding.resource.id.as_str(),
            input.binding.source.as_bytes(),
            AmountBasis::Gross { usd_micros: 1 },
            input.binding.evidence_reference,
            input.binding.period,
        )
    }

    pub(super) fn put_section<'a>(
        builder: &mut ViewBuilder<'a>,
        id: &'a str,
        findings: &[&'a Finding],
        keys: &'a [ResourceKey],
        replace: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let unique_keys = keys
            .iter()
            .fold(Vec::<&ResourceKey>::new(), |mut unique, key| {
                if !unique.contains(&key) {
                    unique.push(key);
                }
                unique
            });
        let coverage: Vec<ResourceCoverageEvidence> = unique_keys
            .iter()
            .map(|key| {
                ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, b"cur://dynamodb")
            })
            .collect();
        let source_links: Vec<_> = unique_keys
            .iter()
            .map(|key| (*key, b"cur://dynamodb" as &[u8]))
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

    pub(super) fn view_for<'a>(
        findings: &'a [&'a Finding],
        keys: &'a [ResourceKey],
    ) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
        let mut builder = ViewBuilder::new();
        put_section(&mut builder, "dynamodb-waste", findings, keys, false)?;
        Ok(builder.finish())
    }

    pub(super) fn capacity_selector(
        check: CheckId,
        stable_id: StableId,
        read: bool,
        write: bool,
    ) -> DynamoDbQuoteSelector {
        DynamoDbQuoteSelector {
            check,
            stable_id,
            read: read.then(|| DynamoDbCapacityQuoteSelector {
                sku: "DDBREAD".to_string(),
                dimension_code: "DDBREAD.TERM.DDBREADDIM".to_string(),
            }),
            write: write.then(|| DynamoDbCapacityQuoteSelector {
                sku: "DDBWRITE".to_string(),
                dimension_code: "DDBWRITE.TERM.DDBWRITEDIM".to_string(),
            }),
        }
    }

    fn quoted_test_rates(
        input: &DynamoDbInput,
        finding: crate::evidence::view::FindingView<'_>,
        read_price: &str,
        write_price: &str,
        currency: &str,
        effective_date: &str,
    ) -> Result<DynamoDbRates, Box<dyn std::error::Error>> {
        let index = quoted_test_index(finding, read_price, write_price, currency, effective_date)?;
        Ok(DynamoDbRates::from_quote(
            &index,
            &DynamoDbQuoteSelector {
                check: input.check,
                stable_id: input.binding.stable_id,
                read: input.evidence.read_capacity_unit_hours.map(|_| {
                    DynamoDbCapacityQuoteSelector {
                        sku: "DDBREAD".to_string(),
                        dimension_code: "DDBREAD.TERM.DDBREADDIM".to_string(),
                    }
                }),
                write: input.evidence.write_capacity_unit_hours.map(|_| {
                    DynamoDbCapacityQuoteSelector {
                        sku: "DDBWRITE".to_string(),
                        dimension_code: "DDBWRITE.TERM.DDBWRITEDIM".to_string(),
                    }
                }),
            },
            input,
            finding,
        )?)
    }

    pub(super) fn quoted_test_index(
        finding: crate::evidence::view::FindingView<'_>,
        read_price: &str,
        write_price: &str,
        currency: &str,
        effective_date: &str,
    ) -> Result<crate::prices::p02::PriceIndex, Box<dyn std::error::Error>> {
        use crate::prices::p02::ingest_offer_file;
        use inventory_fleet_core::Partition;

        let mut read_price_per_unit = serde_json::Map::new();
        read_price_per_unit.insert(
            currency.to_owned(),
            serde_json::Value::String(read_price.to_owned()),
        );
        let mut write_price_per_unit = serde_json::Map::new();
        write_price_per_unit.insert(
            currency.to_owned(),
            serde_json::Value::String(write_price.to_owned()),
        );
        let offer = serde_json::json!({
            "formatVersion": "v1.0",
            "publicationDate": "2024-12-01T00:00:00Z",
            "products": {
                "DDBREAD": {
                    "sku": "DDBREAD",
                    "productFamily": "Database",
                    "attributes": {
                        "servicecode": "AmazonDynamoDB",
                        "regionCode": "us-east-1",
                        "group": "Provisioned read capacity"
                    }
                },
                "DDBWRITE": {
                    "sku": "DDBWRITE",
                    "productFamily": "Database",
                    "attributes": {
                        "servicecode": "AmazonDynamoDB",
                        "regionCode": "us-east-1",
                        "group": "Provisioned write capacity"
                    }
                }
            },
            "terms": {
                "OnDemand": {
                    "DDBREAD": {
                        "DDBREAD.TERM": {
                            "sku": "DDBREAD",
                            "offerTermCode": "TERM",
                            "effectiveDate": effective_date,
                            "termAttributes": {},
                            "priceDimensions": {
                                "DDBREAD.TERM.DDBREADDIM": {
                                    "rateCode": "DDBREAD.TERM.DDBREADDIM",
                                    "description": "DynamoDB read capacity hour",
                                    "unit": "ReadCapacityUnit-Hrs",
                                    "beginRange": "0",
                                    "endRange": "Inf",
                                    "appliesTo": [],
                                    "pricePerUnit": read_price_per_unit
                                }
                            }
                        }
                    },
                    "DDBWRITE": {
                        "DDBWRITE.TERM": {
                            "sku": "DDBWRITE",
                            "offerTermCode": "TERM",
                            "effectiveDate": effective_date,
                            "termAttributes": {},
                            "priceDimensions": {
                                "DDBWRITE.TERM.DDBWRITEDIM": {
                                    "rateCode": "DDBWRITE.TERM.DDBWRITEDIM",
                                    "description": "DynamoDB write capacity hour",
                                    "unit": "WriteCapacityUnit-Hrs",
                                    "beginRange": "0",
                                    "endRange": "Inf",
                                    "appliesTo": [],
                                    "pricePerUnit": write_price_per_unit
                                }
                            }
                        }
                    }
                }
            }
        });
        let owned_offer = offer.to_string();
        let index = ingest_offer_file(
            Partition::Aws,
            finding.resource().region.clone(),
            owned_offer.as_bytes(),
        )?;
        Ok(index)
    }

    fn project_savings(
        check: CheckId,
        kind: &str,
        subject: &str,
        quantity: i128,
        rate: Option<i128>,
        cost_consent: bool,
    ) -> Result<String, String> {
        let resource_key = resource_key(kind, subject).map_err(|error| error.to_string())?;
        let mut input = match check {
            CheckId::IdleProvisionedTable => table_input(subject, quantity),
            CheckId::UnusedSecondaryIndex => index_input(subject, quantity),
        };
        input.binding = dynamodb_binding(
            check,
            kind,
            subject,
            "cur://dynamodb",
            19,
            &mut input.evidence,
        );
        let resource_finding = dynamodb_finding_with_reference(
            check.as_str().as_bytes(),
            subject,
            b"cur://dynamodb",
            AmountBasis::Gross {
                usd_micros: 10_000_000,
            },
            input.binding.evidence_reference,
            19,
        )
        .map_err(|error| error.to_string())?;
        let keys = [resource_key];
        let findings = [&resource_finding];
        let view = view_for(&findings, &keys).map_err(|error| error.to_string())?;
        input = DynamoDbInput::from_finding(
            check,
            input.evidence,
            view.findings().next().ok_or("missing current finding")?,
        )
        .ok_or("finding provenance does not commit to DynamoDB input")?;
        let finding = view.findings().next().ok_or("missing current finding")?;
        let price_index = quoted_test_index(finding, "0.000001", "0.000001", "USD", "2024-01-01")
            .map_err(|error| error.to_string())?;
        let selectors = if rate.is_some() {
            vec![capacity_selector(
                check,
                input.binding.stable_id,
                input.evidence.read_capacity_unit_hours.is_some(),
                input.evidence.write_capacity_unit_hours.is_some(),
            )]
        } else {
            Vec::new()
        };
        let dynamodb_request = request(vec![input.clone()], DynamoDbRates::unpriced());
        let assessment =
            assess_dynamodb_with_quotes(&view, &dynamodb_request, &price_index, &selectors);
        let mut recommendations = recommendations(&view, &assessment);
        let current = current_recommendations(&view, &assessment);
        if recommendations.len() != current.len() {
            return Err("recommendation count differs from current recommendations".to_string());
        }
        let Some(recommendation) = recommendations.pop() else {
            return Err("no recommendation produced".to_string());
        };
        if recommendation.subject_id() != subject {
            return Err("recommendation subject differs from input".to_string());
        }
        if recommendation.check_id() != check.as_str() {
            return Err("recommendation check differs from input".to_string());
        }
        if recommendation.rule_id() != check.as_str().as_bytes() {
            return Err("recommendation rule differs from input".to_string());
        }
        if recommendation.evidence_reference() != input.binding.evidence_reference {
            return Err("recommendation evidence reference differs from input".to_string());
        }
        if recommendation.evidence_period() != input.binding.period {
            return Err("recommendation evidence period differs from input".to_string());
        }
        if rate.is_some() && recommendation.priced_monthly_savings_micros() != Some(quantity) {
            return Err("recommendation savings differ from the quoted amount".to_string());
        }
        let amount_text = priced_amount_text(&recommendation);
        let next_input = savings_input(
            &view,
            &assessment,
            &recommendation,
            amount_text.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "no priced savings row produced".to_string())?;
        let safe =
            safe_report_with_consent(&view, cost_consent).map_err(|error| error.to_string())?;
        encode_savings_csv(&view, &safe, &[next_input]).map_err(|error| error.to_string())
    }

    #[test]
    fn quoted_batch_consumer_preserves_both_check_ids_and_evidence_in_report() {
        let mut table = table_input("tb-0abc1234", 100);
        let mut index = index_input("ix-0abc1234", 200);
        let table_finding = consumer::dynamodb_finding_for_input(&table)
            .unwrap_or_else(|_| panic!("table finding from deployed-bound evidence"));
        let index_finding = consumer::dynamodb_finding_for_input(&index)
            .unwrap_or_else(|_| panic!("index finding from deployed-bound evidence"));
        let keys = [
            table.binding.resource.clone(),
            index.binding.resource.clone(),
        ];
        let findings = [&table_finding, &index_finding];
        let view =
            view_for(&findings, &keys).unwrap_or_else(|_| panic!("two-resource current view"));
        let mut current_findings = view.findings();
        let table_finding_view = current_findings
            .find(|finding| finding.finding() == &table_finding)
            .unwrap_or_else(|| panic!("current table finding"));
        let index_finding_view = current_findings
            .find(|finding| finding.finding() == &index_finding)
            .unwrap_or_else(|| panic!("current index finding"));
        let table_view_finding = view
            .findings()
            .find(|finding| finding.finding() == &table_finding)
            .unwrap_or_else(|| panic!("table finding selected for quote"));
        table = DynamoDbInput::from_finding(
            CheckId::IdleProvisionedTable,
            table.evidence,
            table_finding_view,
        )
        .unwrap_or_else(|| panic!("table input retains its exact observation"));
        index = DynamoDbInput::from_finding(
            CheckId::UnusedSecondaryIndex,
            index.evidence,
            index_finding_view,
        )
        .unwrap_or_else(|| panic!("index input retains its exact observation"));
        let price_index = quoted_test_index(
            table_view_finding,
            "0.000001",
            "0.000001",
            "USD",
            "2024-01-01",
        )
        .unwrap_or_else(|_| panic!("regional DynamoDB quote index"));
        let selectors = [
            capacity_selector(
                CheckId::IdleProvisionedTable,
                table.binding.stable_id,
                true,
                false,
            ),
            capacity_selector(
                CheckId::UnusedSecondaryIndex,
                index.binding.stable_id,
                true,
                false,
            ),
        ];
        let assessment = assess_dynamodb_with_quotes(
            &view,
            &request(
                vec![table.clone(), index.clone()],
                DynamoDbRates::unpriced(),
            ),
            &price_index,
            &selectors,
        );
        assert_eq!(assessment.publication().len(), 2);
        assert_eq!(assessment.priced_total_monthly_savings(), 300);
        let recommendations = current_recommendations(&view, &assessment);
        let mut recommendation_iter = recommendations.iter();
        let table_recommendation = recommendation_iter
            .next()
            .unwrap_or_else(|| panic!("table recommendation"));
        let index_recommendation = recommendation_iter
            .next()
            .unwrap_or_else(|| panic!("index recommendation"));
        assert!(recommendation_iter.next().is_none());
        assert_eq!(recommendations.len(), 2);
        assert_eq!(
            table_recommendation.check_id(),
            CheckId::IdleProvisionedTable.as_str()
        );
        assert_eq!(table_recommendation.subject_id(), "tb-0abc1234");
        assert_eq!(
            table_recommendation.rule_id(),
            CheckId::IdleProvisionedTable.as_str().as_bytes()
        );
        assert_eq!(
            table_recommendation.evidence_reference(),
            table.binding.evidence_reference
        );
        assert_eq!(
            table_recommendation.priced_monthly_savings_micros(),
            Some(100)
        );
        assert_eq!(
            index_recommendation.check_id(),
            CheckId::UnusedSecondaryIndex.as_str()
        );
        assert_eq!(index_recommendation.subject_id(), "ix-0abc1234");
        assert_eq!(
            index_recommendation.rule_id(),
            CheckId::UnusedSecondaryIndex.as_str().as_bytes()
        );
        assert_eq!(
            index_recommendation.evidence_reference(),
            index.binding.evidence_reference
        );
        assert_eq!(
            index_recommendation.priced_monthly_savings_micros(),
            Some(200)
        );
        let amounts = recommendations
            .iter()
            .map(|recommendation| {
                priced_amount_text(recommendation).unwrap_or_else(|| panic!("priced amount"))
            })
            .collect::<Vec<_>>();
        let savings_inputs = recommendations
            .iter()
            .zip(&amounts)
            .map(|(recommendation, amount)| {
                savings_input(
                    &view,
                    &assessment,
                    recommendation,
                    Some(amount),
                    "USD",
                    BillingPeriod::Monthly,
                )
                .unwrap_or_else(|_| panic!("valid recommendation projection"))
                .unwrap_or_else(|| panic!("priced report row"))
            })
            .collect::<Vec<_>>();
        let safe = safe_report_with_consent(&view, true)
            .unwrap_or_else(|_| panic!("consented report view"));
        let csv = encode_savings_csv(&view, &safe, &savings_inputs)
            .unwrap_or_else(|_| panic!("batch report"));
        assert_eq!(
            csv,
            format!(
                "{SAVINGS_CSV_HEADER}123456789012,0.000100,USD,monthly,known\r\n123456789012,0.000200,USD,monthly,known\r\n"
            ),
        );
        let duplicate_selectors = [selectors[0].clone(), selectors[0].clone()];
        let duplicate_assessment = assess_dynamodb_with_quotes(
            &view,
            &request(vec![table.clone()], DynamoDbRates::unpriced()),
            &price_index,
            &duplicate_selectors,
        );
        assert_eq!(duplicate_assessment.publication().len(), 1);
        assert_eq!(duplicate_assessment.priced_total_monthly_savings(), 100);

        let mut conflicting_selector = selectors[0].clone();
        conflicting_selector.read = Some(DynamoDbCapacityQuoteSelector {
            sku: "DDBOTHER".to_owned(),
            dimension_code: "DDBOTHER.TERM.DDBOTHERDIM".to_owned(),
        });
        let conflicting_selectors = [selectors[0].clone(), conflicting_selector];
        let conflicting_assessment = assess_dynamodb_with_quotes(
            &view,
            &request(vec![table.clone()], DynamoDbRates::unpriced()),
            &price_index,
            &conflicting_selectors,
        );
        assert_eq!(conflicting_assessment.publication().len(), 0);
        assert_eq!(
            conflicting_assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        );
    }

    #[test]
    fn quoted_consumer_rejection_after_priced_run_has_no_stale_publication() {
        let valid = table_input("tb-0abc1234", 100);
        let valid_finding = consumer::dynamodb_finding_for_input(&valid)
            .unwrap_or_else(|_| panic!("valid current table finding"));
        let valid_keys = [valid.binding.resource.clone()];
        let valid_findings = [&valid_finding];
        let valid_view =
            view_for(&valid_findings, &valid_keys).unwrap_or_else(|_| panic!("valid current view"));
        let valid_input = DynamoDbInput::from_finding(
            CheckId::IdleProvisionedTable,
            valid.evidence,
            valid_view
                .findings()
                .next()
                .unwrap_or_else(|| panic!("current valid finding")),
        )
        .unwrap_or_else(|| panic!("valid deployed evidence is bound"));
        let price_index = quoted_test_index(
            valid_view
                .findings()
                .next()
                .unwrap_or_else(|| panic!("current valid finding")),
            "0.000001",
            "0.000001",
            "USD",
            "2024-01-01",
        )
        .unwrap_or_else(|_| panic!("regional quote index"));
        let selector = [capacity_selector(
            CheckId::IdleProvisionedTable,
            valid_input.binding.stable_id,
            true,
            false,
        )];
        let priced = assess_dynamodb_with_quotes(
            &valid_view,
            &request(vec![valid_input.clone()], DynamoDbRates::unpriced()),
            &price_index,
            &selector,
        );
        assert_eq!(priced.publication().len(), 1);
        assert_eq!(priced.priced_total_monthly_savings(), 100);

        let scalar_only = assess_dynamodb(
            &valid_view,
            &request(vec![valid_input], DynamoDbRates::resolved(10_000)),
        );
        assert!(scalar_only.publication().is_empty());
        assert_eq!(scalar_only.priced_total_monthly_savings(), 0);
        assert_eq!(
            scalar_only.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        );

        let mut adverse = table_input("tb-0abc1234", 100);
        adverse.evidence.observations_available = false;
        adverse.binding = dynamodb_binding(
            CheckId::IdleProvisionedTable,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            "cur://dynamodb",
            19,
            &mut adverse.evidence,
        );
        let adverse_finding = consumer::dynamodb_finding_for_input(&adverse)
            .unwrap_or_else(|_| panic!("adverse current table finding"));
        let adverse_keys = [adverse.binding.resource.clone()];
        let adverse_findings = [&adverse_finding];
        let adverse_view = view_for(&adverse_findings, &adverse_keys)
            .unwrap_or_else(|_| panic!("adverse current view"));
        let adverse_input = DynamoDbInput::from_finding(
            CheckId::IdleProvisionedTable,
            adverse.evidence,
            adverse_view
                .findings()
                .next()
                .unwrap_or_else(|| panic!("current adverse finding")),
        )
        .unwrap_or_else(|| panic!("observation absence is authentically bound"));
        let rejected = assess_dynamodb_with_quotes(
            &adverse_view,
            &request(vec![adverse_input], DynamoDbRates::unpriced()),
            &price_index,
            &selector,
        );
        assert_eq!(rejected.items().len(), 1);
        assert_eq!(rejected.publication().len(), 0);
        assert_eq!(rejected.priced_total_monthly_savings(), 0);
        let rejected_item = rejected
            .items()
            .first()
            .unwrap_or_else(|| panic!("rejected assessment item"));
        assert_eq!(
            rejected_item.classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation),
        );
        let adverse_recommendations = current_recommendations(&adverse_view, &rejected);
        assert_eq!(adverse_recommendations.len(), 1);
        assert_eq!(
            adverse_recommendations[0].outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingObservation,
            },
        );
    }

    #[test]
    fn quoted_consumer_prices_multiple_capacity_units() {
        let mut input = table_input("tb-0abc1234", 200);
        input.evidence.write_capacity_unit_hours = Some(300);
        input.binding = dynamodb_binding(
            CheckId::IdleProvisionedTable,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            "cur://dynamodb",
            19,
            &mut input.evidence,
        );
        let finding = consumer::dynamodb_finding_for_input(&input)
            .unwrap_or_else(|_| panic!("bound finding"));
        let keys = [input.binding.resource.clone()];
        let findings = [&finding];
        let view = view_for(&findings, &keys).unwrap_or_else(|_| panic!("bound view"));
        let current_finding = view
            .findings()
            .next()
            .unwrap_or_else(|| panic!("current finding"));
        let rebound = DynamoDbInput::from_finding(
            CheckId::IdleProvisionedTable,
            input.evidence,
            current_finding,
        )
        .unwrap_or_else(|| panic!("input remains bound"));
        let price_index =
            quoted_test_index(current_finding, "0.000001", "0.000002", "USD", "2024-01-01")
                .unwrap_or_else(|_| panic!("regional quote index"));
        let selectors = [capacity_selector(
            CheckId::IdleProvisionedTable,
            rebound.binding.stable_id,
            true,
            true,
        )];
        let assessment = assess_dynamodb_with_quotes(
            &view,
            &request(vec![rebound], DynamoDbRates::unpriced()),
            &price_index,
            &selectors,
        );
        assert_eq!(assessment.publication().len(), 1);
        assert_eq!(assessment.priced_total_monthly_savings(), 800);
    }

    #[test]
    fn missing_component_quote_is_unknown_and_never_partially_prices() {
        let mut input = table_input("tb-0abc1234", 200);
        input.evidence.write_capacity_unit_hours = Some(300);
        input.binding = dynamodb_binding(
            CheckId::IdleProvisionedTable,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            "cur://dynamodb",
            20,
            &mut input.evidence,
        );
        let finding = consumer::dynamodb_finding_for_input(&input)
            .unwrap_or_else(|_| panic!("bound finding"));
        let keys = [input.binding.resource.clone()];
        let findings = [&finding];
        let view = view_for(&findings, &keys).unwrap_or_else(|_| panic!("bound view"));
        let current = view
            .findings()
            .next()
            .unwrap_or_else(|| panic!("current finding"));
        let rebound =
            DynamoDbInput::from_finding(CheckId::IdleProvisionedTable, input.evidence, current)
                .unwrap_or_else(|| panic!("input remains bound"));
        let price_index = quoted_test_index(current, "0.000001", "0.000002", "USD", "2024-01-01")
            .unwrap_or_else(|_| panic!("regional quote index"));
        let read_only = [capacity_selector(
            CheckId::IdleProvisionedTable,
            rebound.binding.stable_id,
            true,
            false,
        )];
        let assessment = assess_dynamodb_with_quotes(
            &view,
            &request(vec![rebound], DynamoDbRates::unpriced()),
            &price_index,
            &read_only,
        );
        assert!(assessment.publication().is_empty());
        let assessment_item = assessment
            .items()
            .first()
            .unwrap_or_else(|| panic!("assessment item"));
        assert_eq!(
            assessment_item.classification,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn quote_authority_rejects_wrong_unit_currency_and_future_date() {
        let input = table_input("tb-0abc1234", 100);
        let resource_finding =
            dynamodb_finding_for_input(&input).unwrap_or_else(|_| panic!("valid finding"));
        let keys = [input.binding.resource.clone()];
        let findings = [&resource_finding];
        let view = view_for(&findings, &keys).unwrap_or_else(|_| panic!("valid view"));
        let finding = view
            .findings()
            .next()
            .unwrap_or_else(|| panic!("current finding"));
        let non_usd =
            quoted_test_rates(&input, finding, "0.000001", "0.000001", "EUR", "2024-01-01");
        assert!(non_usd.is_err());
        assert!(
            quoted_test_rates(&input, finding, "0.000001", "0.000001", "USD", "2025-01-02",)
                .is_err()
        );
        let recovered =
            quoted_test_rates(&input, finding, "0.000001", "0.000001", "USD", "2024-01-01")
                .unwrap_or_else(|_| panic!("exact quote resolves"));
        assert_eq!(recovered.read_rate_per_unit_hour, Some(10_000));
        assert_eq!(recovered.write_rate_per_unit_hour, None);
        assert!(recovered.authority.is_some());
    }

    #[test]
    fn quote_authority_controls_priced_and_unpriced_savings_rows() {
        let unquoted = project_savings(
            CheckId::IdleProvisionedTable,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            100,
            Some(1),
            true,
        );
        let csv = unquoted.unwrap_or_else(|_| panic!("unquoted projection is rejected"));
        assert!(csv.contains("123456789012,0.000100,USD,monthly,known\r\n"));
        let unavailable = project_savings(
            CheckId::IdleProvisionedTable,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            100,
            None,
            true,
        );
        assert!(unavailable.is_err());
    }

    #[test]
    fn priced_table_projects_a_known_savings_row() {
        let csv = project_savings(
            CheckId::IdleProvisionedTable,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            100,
            Some(1),
            true,
        )
        .unwrap_or_else(|_| panic!("priced table projects"));
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,0.000100,USD,monthly,known\r\n")
        );
    }

    #[test]
    fn priced_savings_require_usd_monthly_metadata() {
        let input = table_input("tb-metadata", 200);
        let finding = consumer::dynamodb_finding_for_input(&input)
            .unwrap_or_else(|_| panic!("metadata finding"));
        let keys = [input.binding.resource.clone()];
        let findings = [&finding];
        let view = consumer::view_for(&findings, &keys).unwrap_or_else(|_| panic!("metadata view"));
        let finding_view = view
            .findings()
            .next()
            .unwrap_or_else(|| panic!("metadata finding view"));
        let price_index =
            consumer::quoted_test_index(finding_view, "0.000001", "0.000001", "USD", "2024-01-01")
                .unwrap_or_else(|_| panic!("metadata price index"));
        let selectors = [consumer::capacity_selector(
            input.check,
            input.binding.stable_id,
            true,
            false,
        )];
        let priced_request = request(vec![input.clone()], DynamoDbRates::unpriced());
        let assessment =
            assess_dynamodb_with_quotes(&view, &priced_request, &price_index, &selectors);
        let recommendations = current_recommendations(&view, &assessment);
        assert_eq!(recommendations.len(), 1);
        let recommendation = recommendations
            .first()
            .unwrap_or_else(|| panic!("metadata recommendation"));
        let amount = priced_amount_text(recommendation);
        assert_eq!(amount.as_deref(), Some("0.000200"));
        assert!(
            savings_input(
                &view,
                &assessment,
                recommendation,
                amount.as_deref(),
                "USD",
                BillingPeriod::Monthly,
            )
            .unwrap_or_else(|_| panic!("USD/Monthly accepted"))
            .is_some()
        );
        assert_eq!(
            savings_input(
                &view,
                &assessment,
                recommendation,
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
                recommendation,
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
                recommendation,
                Some("999.00"),
                "EUR",
                BillingPeriod::Annual,
            ),
            Err(SavingsInputError::InvalidAmount)
        );
        let unpriced_request = request(vec![input], DynamoDbRates::unpriced());
        let unpriced_assessment =
            assess_dynamodb_with_quotes(&view, &unpriced_request, &price_index, &[]);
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
            )
            .unwrap_or_else(|_| panic!("unpriced is not an error"))
            .is_none()
        );
    }

    #[test]
    fn unused_index_projects_its_own_known_savings_row() {
        let csv = project_savings(
            CheckId::UnusedSecondaryIndex,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            200,
            Some(1),
            true,
        )
        .unwrap_or_else(|_| panic!("priced index projects"));
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,0.000200,USD,monthly,known\r\n")
        );
    }

    #[test]
    fn amount_is_withheld_and_coverage_unknown_without_cost_consent() {
        let csv = project_savings(
            CheckId::IdleProvisionedTable,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            100,
            Some(1),
            false,
        )
        .unwrap_or_else(|_| panic!("projection without consent"));
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
        assert!(!csv.contains(",0,"));
    }

    #[test]
    fn rejected_subject_projects_nothing_and_recovery_projects_again() {
        let rejected = project_savings(
            CheckId::IdleProvisionedTable,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            100,
            None,
            true,
        );
        assert!(rejected.is_err());
        let recovered = project_savings(
            CheckId::IdleProvisionedTable,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            100,
            Some(1),
            true,
        )
        .unwrap_or_else(|_| panic!("recovered projection"));
        assert!(recovered.contains("0.000100"));
        assert!(!recovered.contains(",0,"));
    }

    #[test]
    fn unpriced_consumer_results_keep_id_evidence_and_explicit_reasons() {
        let mut table_case = table_input("tb-0abc1234", 100);
        table_case.evidence.age_days = 0;
        table_case.binding = dynamodb_binding(
            CheckId::IdleProvisionedTable,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            "cur://dynamodb",
            19,
            &mut table_case.evidence,
        );
        let table_finding = dynamodb_finding_with_reference(
            CheckId::IdleProvisionedTable.as_str().as_bytes(),
            "tb-0abc1234",
            b"cur://dynamodb",
            AmountBasis::Gross {
                usd_micros: 10_000_000,
            },
            table_case.binding.evidence_reference,
            19,
        )
        .unwrap_or_else(|_| panic!("bound table finding"));
        let table_keys = [table_case.binding.resource.clone()];
        let table_findings = [&table_finding];
        let table_view =
            view_for(&table_findings, &table_keys).unwrap_or_else(|_| panic!("table view"));
        assert!(
            DynamoDbInput::from_finding(
                CheckId::IdleProvisionedTable,
                DynamoDbEvidence {
                    observed_read_units: Some(1),
                    ..table_case.evidence
                },
                table_view
                    .findings()
                    .next()
                    .unwrap_or_else(|| panic!("current finding")),
            )
            .is_none()
        );
        let table_evidence_reference = table_case.binding.evidence_reference;
        let table_assessment = assess_dynamodb(
            &table_view,
            &request(vec![table_case], DynamoDbRates::unpriced()),
        );
        let table_recommendations = current_recommendations(&table_view, &table_assessment);
        assert_eq!(table_recommendations.len(), 1);
        let table = table_recommendations
            .first()
            .unwrap_or_else(|| panic!("table recommendation"));
        assert_eq!(table.subject_id(), "tb-0abc1234");
        assert_eq!(table.check, CheckId::IdleProvisionedTable);
        assert_eq!(table.evidence_reference(), table_evidence_reference);
        assert_eq!(table.evidence_period(), 19);
        assert_eq!(
            table.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingRate,
            }
        );
        assert_eq!(table.priced_monthly_savings_micros(), None);
        assert!(
            savings_input(
                &table_view,
                &table_assessment,
                table,
                None,
                "USD",
                BillingPeriod::Monthly,
            )
            .unwrap_or_else(|_| panic!("unpriced table is not an error"))
            .is_none()
        );

        let mut index_input = index_input("ix-0abc1234", 24);
        index_input.evidence.observations_available = false;
        index_input.binding = dynamodb_binding(
            CheckId::UnusedSecondaryIndex,
            "AWS::DynamoDB::Table",
            "ix-0abc1234",
            "cur://dynamodb",
            20,
            &mut index_input.evidence,
        );
        let index_finding = dynamodb_finding_with_reference(
            CheckId::UnusedSecondaryIndex.as_str().as_bytes(),
            "ix-0abc1234",
            b"cur://dynamodb",
            AmountBasis::Gross {
                usd_micros: 24_000_000,
            },
            index_input.binding.evidence_reference,
            20,
        )
        .unwrap_or_else(|_| panic!("index finding"));
        let index_keys = [index_input.binding.resource.clone()];
        let index_findings = [&index_finding];
        let index_view =
            view_for(&index_findings, &index_keys).unwrap_or_else(|_| panic!("index view"));
        let index_evidence_reference = index_input.binding.evidence_reference;
        let index_assessment = assess_dynamodb(
            &index_view,
            &request(vec![index_input], DynamoDbRates::resolved(10_000)),
        );
        let index_recommendations = current_recommendations(&index_view, &index_assessment);
        assert_eq!(index_recommendations.len(), 1);
        let index = index_recommendations
            .first()
            .unwrap_or_else(|| panic!("index recommendation"));
        assert_eq!(index.subject_id(), "ix-0abc1234");
        assert_eq!(index.check, CheckId::UnusedSecondaryIndex);
        assert_eq!(index.evidence_reference(), index_evidence_reference);
        assert_eq!(index.evidence_period(), 20);
        assert_eq!(
            index.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingObservation,
            }
        );
        assert!(
            savings_input(
                &index_view,
                &index_assessment,
                index,
                None,
                "USD",
                BillingPeriod::Monthly,
            )
            .unwrap_or_else(|_| panic!("unpriced index is not an error"))
            .is_none()
        );

        let mut active_input = super::table_input("tb-0abc1234", 100);
        active_input.evidence.observations_available = false;
        active_input.binding = dynamodb_binding(
            CheckId::IdleProvisionedTable,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            "cur://dynamodb",
            19,
            &mut active_input.evidence,
        );
        let active_finding = dynamodb_finding_with_reference(
            CheckId::IdleProvisionedTable.as_str().as_bytes(),
            "tb-0abc1234",
            b"cur://dynamodb",
            AmountBasis::Gross { usd_micros: 1 },
            active_input.binding.evidence_reference,
            19,
        )
        .unwrap_or_else(|_| panic!("bound active finding"));
        let active_keys = [active_input.binding.resource.clone()];
        let active_findings = [&active_finding];
        let active_view =
            view_for(&active_findings, &active_keys).unwrap_or_else(|_| panic!("active view"));
        let active = assess_dynamodb(
            &active_view,
            &request(vec![active_input], DynamoDbRates::resolved(10_000)),
        );
        assert!(current_recommendations(&table_view, &active).is_empty());
    }

    fn with_savings_recommendation<T>(
        rates: DynamoDbRates,
        check: impl FnOnce(&AssessmentView<'_>, &DynamoDbAssessment, &SavingsRecommendation<'_>) -> T,
    ) -> T {
        let mut input = table_input("tb-0abc1234", 100);
        input.binding = dynamodb_binding(
            CheckId::IdleProvisionedTable,
            "AWS::DynamoDB::Table",
            "tb-0abc1234",
            "cur://dynamodb",
            19,
            &mut input.evidence,
        );
        let finding =
            dynamodb_finding_for_input(&input).unwrap_or_else(|_| panic!("bound table finding"));
        let keys = [input.binding.resource.clone()];
        let findings = [&finding];
        let view = view_for(&findings, &keys).unwrap_or_else(|_| panic!("table view"));
        let current = view
            .findings()
            .next()
            .unwrap_or_else(|| panic!("current table finding"));
        let bound = DynamoDbInput::from_finding(input.check, input.evidence, current)
            .unwrap_or_else(|| panic!("table input binds to current finding"));
        let assessment = assess_dynamodb(&view, &request(vec![bound], rates));
        let recommendation = current_recommendations(&view, &assessment)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("current table recommendation"));
        check(&view, &assessment, &recommendation)
    }

    fn with_priced_savings_recommendation<T>(
        check: impl FnOnce(
            &AssessmentView<'_>,
            &DynamoDbAssessment,
            &SavingsRecommendation<'_>,
            &str,
        ) -> T,
    ) -> T {
        let input = table_input("tb-0abc1234", 100);
        let finding =
            dynamodb_finding_for_input(&input).unwrap_or_else(|_| panic!("bound table finding"));
        let keys = [input.binding.resource.clone()];
        let findings = [&finding];
        let view = view_for(&findings, &keys).unwrap_or_else(|_| panic!("table view"));
        let current = view
            .findings()
            .next()
            .unwrap_or_else(|| panic!("current table finding"));
        let bound = DynamoDbInput::from_finding(input.check, input.evidence, current)
            .unwrap_or_else(|| panic!("table input binds to current finding"));
        let price_index = quoted_test_index(current, "0.000001", "0.000001", "USD", "2024-01-01")
            .unwrap_or_else(|_| panic!("table quote index"));
        let selectors = [capacity_selector(
            bound.check,
            bound.binding.stable_id,
            bound.evidence.read_capacity_unit_hours.is_some(),
            bound.evidence.write_capacity_unit_hours.is_some(),
        )];
        let assessment = assess_dynamodb_with_quotes(
            &view,
            &request(vec![bound], DynamoDbRates::unpriced()),
            &price_index,
            &selectors,
        );
        let recommendation = current_recommendations(&view, &assessment)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("current table recommendation"));
        let amount =
            priced_amount_text(&recommendation).unwrap_or_else(|| panic!("priced table amount"));
        check(&view, &assessment, &recommendation, &amount)
    }

    #[test]
    fn savings_input_rejects_non_usd_before_checking_the_period() {
        with_priced_savings_recommendation(|view, assessment, recommendation, amount| {
            for period in [BillingPeriod::Monthly, BillingPeriod::Annual] {
                let error = savings_input(
                    view,
                    assessment,
                    recommendation,
                    Some(amount),
                    "EUR",
                    period,
                )
                .err();
                assert_eq!(error, Some(SavingsInputError::InvalidCurrency));
            }
        });
    }

    #[test]
    fn savings_input_rejects_usd_with_every_unsupported_period() {
        with_priced_savings_recommendation(|view, assessment, recommendation, amount| {
            for period in [
                BillingPeriod::Hourly,
                BillingPeriod::Daily,
                BillingPeriod::Weekly,
                BillingPeriod::Quarterly,
                BillingPeriod::Annual,
            ] {
                let error = savings_input(
                    view,
                    assessment,
                    recommendation,
                    Some(amount),
                    "USD",
                    period,
                )
                .err();
                assert_eq!(error, Some(SavingsInputError::InvalidAmount));
            }
        });
    }

    #[test]
    fn unpriced_recommendation_has_no_savings_input_for_any_label() {
        with_savings_recommendation(
            DynamoDbRates::unpriced(),
            |view, assessment, recommendation| {
                assert_eq!(
                    recommendation.outcome,
                    SavingsOutcome::NotPriced {
                        reason: NotAssessedReason::MissingRate,
                    }
                );
                let input = savings_input(
                    view,
                    assessment,
                    recommendation,
                    None,
                    "EUR",
                    BillingPeriod::Annual,
                )
                .unwrap_or_else(|_| panic!("unpriced table is not an error"));
                assert!(input.is_none());
            },
        );
    }

    #[test]
    fn savings_input_accepts_usd_with_monthly_period() {
        with_priced_savings_recommendation(|view, assessment, recommendation, amount| {
            let input = savings_input(
                view,
                assessment,
                recommendation,
                Some(amount),
                "USD",
                BillingPeriod::Monthly,
            )
            .unwrap_or_else(|_| panic!("USD monthly savings input"))
            .unwrap_or_else(|| panic!("priced savings row"));
            assert_eq!(input.amount().map(|value| value.as_str()), Some(amount));
            assert_eq!(input.currency().as_str(), "USD");
            assert_eq!(input.billing_period(), BillingPeriod::Monthly);
        });
    }
}

#[test]
fn positive_table_and_index_isolate_their_ids() {
    let policy = DynamoDbPolicy {
        savings_threshold: 0,
        ..DynamoDbPolicy::default_policy()
    };
    let rates = DynamoDbRates::resolved(10_000);
    let table = table_ev(true, 10, 45);
    assert_eq!(
        classify(CheckId::IdleProvisionedTable, table, policy, rates),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        classify(CheckId::UnusedSecondaryIndex, table, policy, rates),
        Classification::NotEligible
    );
    let mut index = index_ev(true, 0, 24, 45);
    index.read_capacity_unit_hours = Some(24);
    assert_eq!(
        classify(CheckId::UnusedSecondaryIndex, index, policy, rates),
        Classification::Priced {
            monthly_savings: 24
        }
    );
    assert_eq!(
        classify(CheckId::IdleProvisionedTable, index, policy, rates),
        Classification::NotEligible
    );
    assert_eq!(
        CheckId::IdleProvisionedTable.as_str(),
        "wdynamodb01.idle_provisioned_table"
    );
    assert_eq!(
        CheckId::UnusedSecondaryIndex.as_str(),
        "wdynamodb01.unused_secondary_index"
    );
}

#[test]
fn on_demand_table_is_not_eligible_for_idle_provisioned() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(10_000);
    let mut evidence = table_ev(true, 10, 45);
    evidence.billing_mode = BillingMode::OnDemand;
    assert_eq!(
        classify(CheckId::IdleProvisionedTable, evidence, policy, rates),
        Classification::NotEligible
    );
}

#[test]
fn distinct_indexes_on_one_table_keep_separate_bound_results() {
    let table_id = "tb-0abc1234";
    let first = index_input_named(table_id, 100, "gsi-by-customer");
    let second = index_input_named(table_id, 250, "gsi-by-status");
    let findings = [
        match consumer::dynamodb_finding_for_input(&first) {
            Ok(finding) => finding,
            Err(_) => panic!("first GSI finding"),
        },
        match consumer::dynamodb_finding_for_input(&second) {
            Ok(finding) => finding,
            Err(_) => panic!("second GSI finding"),
        },
    ];
    let keys = [
        first.binding.resource.clone(),
        second.binding.resource.clone(),
    ];
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let view = match consumer::view_for(&finding_refs, &keys) {
        Ok(view) => view,
        Err(_) => panic!("two GSI findings on parent table"),
    };
    let current_finding = match view.findings().next() {
        Some(finding) => finding,
        None => panic!("current GSI finding"),
    };
    let index = match consumer::quoted_test_index(
        current_finding,
        "0.000001",
        "0.000001",
        "USD",
        "2024-01-01",
    ) {
        Ok(index) => index,
        Err(_) => panic!("DynamoDB price fixture"),
    };
    let selectors = [
        consumer::capacity_selector(first.check, first.binding.stable_id, true, false),
        consumer::capacity_selector(second.check, second.binding.stable_id, true, false),
    ];
    let assessment_request = request(
        vec![first.clone(), second.clone()],
        DynamoDbRates::unpriced(),
    );
    let assessment = assess_dynamodb_with_quotes(&view, &assessment_request, &index, &selectors);
    assert_eq!(assessment.items().len(), 2);
    assert_eq!(assessment.publication().len(), 2);
    assert_eq!(assessment.priced_total_monthly_savings(), 350);
    let mut item_iter = assessment.items().iter();
    let first_item = match item_iter.next() {
        Some(item) => item,
        None => panic!("first assessment item"),
    };
    let second_item = match item_iter.next() {
        Some(item) => item,
        None => panic!("second assessment item"),
    };
    assert!(item_iter.next().is_none());
    assert_eq!(first_item.binding.resource, second_item.binding.resource);
    assert_eq!(
        first_item.binding.index_identity,
        Some(index_identity(table_id, "gsi-by-customer"))
    );
    assert_eq!(
        second_item.binding.index_identity,
        Some(index_identity(table_id, "gsi-by-status"))
    );
    assert_ne!(
        first_item.binding.evidence_reference,
        second_item.binding.evidence_reference
    );

    let recommendations = current_recommendations(&view, &assessment);
    assert_eq!(recommendations.len(), 2);
    for (input, recommendation, item) in [
        (&first, &recommendations[0], first_item),
        (&second, &recommendations[1], second_item),
    ] {
        assert_eq!(recommendation.subject_id(), table_id);
        assert_eq!(recommendation.check, CheckId::UnusedSecondaryIndex);
        assert_eq!(
            recommendation.evidence_reference(),
            item.binding.evidence_reference
        );
        assert_eq!(
            recommendation.evidence_reference(),
            input.binding.evidence_reference
        );
        assert_eq!(
            recommendation.priced_monthly_savings_micros(),
            input.evidence.read_capacity_unit_hours,
        );
        let amount = priced_amount_text(recommendation);
        let projected = match savings_input(
            &view,
            &assessment,
            recommendation,
            amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        ) {
            Ok(Some(projected)) => projected,
            Ok(None) => panic!("priced GSI report row"),
            Err(_) => panic!("GSI recommendation projection"),
        };
        assert_eq!(projected.finding_id(), item.binding.stable_id);
    }
    let amounts = recommendations
        .iter()
        .map(|recommendation| priced_amount_text(recommendation))
        .collect::<Vec<_>>();
    let savings_inputs = recommendations
        .iter()
        .zip(amounts.iter())
        .map(|(recommendation, amount)| {
            match savings_input(
                &view,
                &assessment,
                recommendation,
                amount.as_deref(),
                "USD",
                BillingPeriod::Monthly,
            ) {
                Ok(Some(projected)) => projected,
                Ok(None) => panic!("priced GSI report row"),
                Err(_) => panic!("correct GSI recommendation projection"),
            }
        })
        .collect::<Vec<_>>();
    let safe = match safe_report_with_consent(&view, true) {
        Ok(safe) => safe,
        Err(_) => panic!("consented GSI report view"),
    };
    let csv = match encode_savings_csv(&view, &safe, &savings_inputs) {
        Ok(csv) => csv,
        Err(_) => panic!("both GSI savings rows"),
    };
    assert_eq!(
        csv,
        format!(
            "{SAVINGS_CSV_HEADER}123456789012,0.000100,USD,monthly,known\r\n123456789012,0.000250,USD,monthly,known\r\n"
        )
    );
}

#[test]
fn on_demand_index_is_not_eligible_for_unused_secondary_index() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(10_000);
    let mut evidence = index_ev(true, 0, 1, 45);
    evidence.billing_mode = BillingMode::OnDemand;
    assert_eq!(
        classify(CheckId::UnusedSecondaryIndex, evidence, policy, rates),
        Classification::NotEligible
    );
}

#[test]
fn near_miss_threshold_either_side() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(10_000);
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            table_ev(true, 100, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 100
        }
    );
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            table_ev(true, 99, 45),
            policy,
            rates
        ),
        Classification::BelowThreshold { monthly_cost: 99 }
    );
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            table_ev(true, 101, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 101
        }
    );
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            table_ev(true, 0, 45),
            policy,
            rates
        ),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
}

#[test]
fn retention_lookback_boundary_blocks_guidance() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(10_000);
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            table_ev(true, 100, 29),
            policy,
            rates
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            table_ev(true, 100, 30),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 100
        }
    );
    assert_eq!(
        classify(
            CheckId::UnusedSecondaryIndex,
            {
                let mut evidence = index_ev(true, 0, 200, 29);
                evidence.read_capacity_unit_hours = Some(200);
                evidence
            },
            policy,
            rates
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnusedSecondaryIndex,
            {
                let mut evidence = index_ev(true, 0, 200, 30);
                evidence.read_capacity_unit_hours = Some(200);
                evidence
            },
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 200
        }
    );
}

#[test]
fn missing_fields_are_not_assessed_with_explicit_reasons() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(10_000);
    let mut evidence = table_ev(true, 100, 45);
    evidence.deployed_resource_digest = None;
    assert_eq!(
        classify(CheckId::IdleProvisionedTable, evidence, policy, rates),
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    );
    let mut next_evidence = table_ev(true, 100, 45);
    next_evidence.read_capacity_unit_hours = Some(-1);
    assert_eq!(
        classify(CheckId::IdleProvisionedTable, next_evidence, policy, rates),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let pending_evidence = table_ev(true, 100, 45);
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            pending_evidence,
            policy,
            DynamoDbRates {
                read_rate_per_unit_hour: None,
                write_rate_per_unit_hour: None,
                authority: None
            }
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            pending_evidence,
            policy,
            DynamoDbRates {
                read_rate_per_unit_hour: Some(-1),
                write_rate_per_unit_hour: None,
                authority: None
            }
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let mut fresh_evidence = table_ev(true, 100, 45);
    fresh_evidence.observations_available = false;
    assert_eq!(
        classify(CheckId::IdleProvisionedTable, fresh_evidence, policy, rates),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    let mut upcoming_evidence = table_ev(true, 100, 45);
    upcoming_evidence.lookback_hours = None;
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            upcoming_evidence,
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
    let mut later_evidence = table_ev(true, 100, 45);
    later_evidence.lookback_hours = Some(24);
    assert_eq!(
        classify(CheckId::IdleProvisionedTable, later_evidence, policy, rates),
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    );
    let mut lookback_evidence = index_ev(true, 0, 200, 45);
    lookback_evidence.lookback_hours = Some(335);
    assert_eq!(
        classify(
            CheckId::UnusedSecondaryIndex,
            lookback_evidence,
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    );
    let mut candidate_evidence = table_ev(true, 100, 45);
    candidate_evidence.observed_read_units = Some(5);
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            candidate_evidence,
            policy,
            rates
        ),
        Classification::NotEligible
    );
    let mut index_evidence = index_ev(true, 0, 200, 45);
    index_evidence.table_read_units = None;
    assert_eq!(
        classify(CheckId::UnusedSecondaryIndex, index_evidence, policy, rates),
        Classification::NotAssessed(NotAssessedReason::MissingTableObservation)
    );
    let mut incoming_evidence = index_ev(true, 0, 0, 45);
    incoming_evidence.read_capacity_unit_hours = Some(0);
    assert_eq!(
        classify(
            CheckId::UnusedSecondaryIndex,
            incoming_evidence,
            policy,
            rates
        ),
        Classification::NotEligible
    );
    let mut queued_ev = index_ev(true, 7, 200, 45);
    queued_ev.read_capacity_unit_hours = Some(0);
    assert_eq!(
        classify(CheckId::UnusedSecondaryIndex, queued_ev, policy, rates),
        Classification::NotEligible
    );
    let mut upcoming_event = table_ev(true, 100, 45);
    upcoming_event.read_capacity_unit_hours = Some(i128::MAX);
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            upcoming_event,
            policy,
            DynamoDbRates::resolved(20_000),
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    let next_policy = DynamoDbPolicy {
        idle_read_threshold: -1,
        ..DynamoDbPolicy::default_policy()
    };
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            table_ev(true, 100, 45),
            next_policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
}

#[test]
fn unused_index_public_boundary_threshold_duplicate_rejection_and_recovery() {
    let policy = DynamoDbPolicy {
        savings_threshold: 100,
        ..DynamoDbPolicy::default_policy()
    };
    let rates = DynamoDbRates::resolved(10_000);

    for (quantity, expected) in [
        (99, Classification::BelowThreshold { monthly_cost: 99 }),
        (
            100,
            Classification::Priced {
                monthly_savings: 100,
            },
        ),
        (
            101,
            Classification::Priced {
                monthly_savings: 101,
            },
        ),
    ] {
        let evidence = {
            let mut evidence = index_ev(true, 0, 1, 45);
            evidence.read_capacity_unit_hours = Some(quantity);
            evidence.index_identity = Some(index_identity("tb-0indexbound", "gsi-boundary"));
            evidence
        };
        assert_eq!(
            classify(CheckId::UnusedSecondaryIndex, evidence, policy, rates),
            expected
        );
        let input = index_input_named("tb-0indexbound", quantity, "gsi-boundary");
        let request = DynamoDbRequest {
            inputs: vec![input.clone(), input.clone()],
            rates,
            policy,
        };
        let assessment = assess_against(&request, &[input.clone()]);
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(
            at(assessment.items(), 0).check,
            CheckId::UnusedSecondaryIndex
        );
        assert_eq!(
            at(assessment.items(), 0).binding.stable_id,
            input.binding.stable_id
        );
        assert_eq!(
            at(assessment.items(), 0).binding.evidence_reference,
            input.binding.evidence_reference
        );
        assert_eq!(at(assessment.items(), 0).evidence, input.evidence);
        assert_eq!(
            at(assessment.items(), 0).classification,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
    }

    let valid = index_input_named("tb-0indexrecovery", 200, "gsi-recovery");
    let accepted = assess_against(&request(vec![valid.clone()], rates), &[valid.clone()]);
    assert_eq!(accepted.items().len(), 1);
    assert!(accepted.publication().is_empty());
    assert_eq!(
        at(accepted.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(at(accepted.items(), 0).check, CheckId::UnusedSecondaryIndex);
    assert_eq!(
        at(accepted.items(), 0).binding.evidence_reference,
        valid.binding.evidence_reference
    );
    assert_eq!(
        classify(CheckId::UnusedSecondaryIndex, valid.evidence, policy, rates),
        Classification::Priced {
            monthly_savings: 200
        }
    );

    let mut short_lookback = valid.clone();
    short_lookback.evidence.lookback_hours = Some(335);
    short_lookback.binding = dynamodb_binding(
        CheckId::UnusedSecondaryIndex,
        "AWS::DynamoDB::Table",
        "tb-0indexrecovery",
        "cur://dynamodb",
        20,
        &mut short_lookback.evidence,
    );
    assert_eq!(
        classify(
            CheckId::UnusedSecondaryIndex,
            short_lookback.evidence,
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    );
    let crossed_short_lookback = assess_against(
        &request(vec![short_lookback.clone()], rates),
        &[valid.clone()],
    );
    assert_eq!(crossed_short_lookback.items().len(), 1);
    assert_eq!(
        at(crossed_short_lookback.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    let inner_short_lookback = assess_against(
        &request(vec![short_lookback.clone()], rates),
        &[short_lookback],
    );
    assert_eq!(inner_short_lookback.items().len(), 1);
    assert_eq!(
        at(inner_short_lookback.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    );
    assert!(inner_short_lookback.publication().is_empty());
    assert_eq!(inner_short_lookback.priced_total_monthly_savings(), 0);

    let mut rejected = valid.clone();
    rejected.evidence.table_read_units = None;
    rejected.binding = dynamodb_binding(
        CheckId::UnusedSecondaryIndex,
        "AWS::DynamoDB::Table",
        "tb-0indexrecovery",
        "cur://dynamodb",
        20,
        &mut rejected.evidence,
    );
    assert_eq!(
        classify(
            CheckId::UnusedSecondaryIndex,
            rejected.evidence,
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingTableObservation)
    );
    let crossed_rejected =
        assess_against(&request(vec![rejected.clone()], rates), &[valid.clone()]);
    assert_eq!(crossed_rejected.items().len(), 1);
    assert_eq!(
        at(crossed_rejected.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    let rejected_copy = assess_against(&request(vec![rejected.clone()], rates), &[rejected]);
    assert_eq!(rejected_copy.items().len(), 1);
    assert!(rejected_copy.publication().is_empty());
    assert_eq!(rejected_copy.priced_total_monthly_savings(), 0);
    assert_eq!(
        at(rejected_copy.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::MissingTableObservation)
    );

    let mut active = valid.clone();
    active.evidence.observed_read_units = Some(1);
    active.binding = dynamodb_binding(
        CheckId::UnusedSecondaryIndex,
        "AWS::DynamoDB::Table",
        "tb-0indexrecovery",
        "cur://dynamodb",
        20,
        &mut active.evidence,
    );
    assert_eq!(
        classify(
            CheckId::UnusedSecondaryIndex,
            active.evidence,
            policy,
            rates
        ),
        Classification::NotEligible
    );
    let crossed_active = assess_against(&request(vec![active.clone()], rates), &[valid.clone()]);
    assert_eq!(crossed_active.items().len(), 1);
    assert_eq!(
        at(crossed_active.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    let active_copy = assess_against(&request(vec![active.clone()], rates), &[active]);
    assert_eq!(
        at(active_copy.items(), 0).classification,
        Classification::NotEligible
    );
    assert!(active_copy.publication().is_empty());

    let recovered = assess_against(&request(vec![valid.clone()], rates), &[valid.clone()]);
    assert_eq!(recovered.items().len(), accepted.items().len());
    assert_eq!(recovered.publication(), accepted.publication());
    assert_eq!(recovered.priced_total_monthly_savings(), 0);
    assert_eq!(
        at(recovered.items(), 0).classification,
        at(accepted.items(), 0).classification
    );
    assert_eq!(
        at(recovered.items(), 0).check,
        at(accepted.items(), 0).check
    );
    assert_eq!(
        at(recovered.items(), 0).binding.stable_id,
        at(accepted.items(), 0).binding.stable_id
    );
    assert_eq!(
        at(recovered.items(), 0).binding.evidence_reference,
        at(accepted.items(), 0).binding.evidence_reference
    );
    assert_eq!(
        at(recovered.items(), 0).evidence,
        at(accepted.items(), 0).evidence
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 8,
        rng_seed: proptest::test_runner::RngSeed::Fixed(10101),
        ..ProptestConfig::default()
    })]

    #[test]
    fn changing_any_bound_observation_blocks_both_policy_ids(
        quantity in 100i128..10_000,
    ) {
        for check in [CheckId::IdleProvisionedTable, CheckId::UnusedSecondaryIndex] {
            let original = match check {
                CheckId::IdleProvisionedTable => table_input("tb-0propbound", quantity),
                CheckId::UnusedSecondaryIndex => index_input("tb-0propbound", quantity),
            };
            let finding = match consumer::dynamodb_finding_for_input(&original) {
                Ok(finding) => finding,
                Err(error) => {
                    return Err(proptest::test_runner::TestCaseError::fail(
                        error.to_string(),
                    ));
                }
            };
            let keys = [original.binding.resource.clone()];
            let findings = [&finding];
            let view = match consumer::view_for(&findings, &keys) {
                Ok(view) => view,
                Err(error) => {
                    return Err(proptest::test_runner::TestCaseError::fail(
                        error.to_string(),
                    ));
                }
            };
            let accepted = assess_dynamodb(
                &view,
                &request(vec![original.clone()], DynamoDbRates::unpriced()),
            );
            prop_assert_eq!(accepted.items().len(), 1);
            prop_assert_eq!(
                accepted.items().first().map(|item| item.check),
                Some(check)
            );
            prop_assert_eq!(
                accepted.items().first().map(|item| item.evidence),
                Some(original.evidence)
            );
            prop_assert_eq!(
                accepted.items().first().map(|item| item.classification),
                Some(Classification::NotAssessed(NotAssessedReason::MissingRate))
            );
            prop_assert!(accepted.publication().is_empty());
            prop_assert_eq!(accepted.priced_total_monthly_savings(), 0);

            for mutation in 0u8..11 {
                let mut changed = original.clone();
                match mutation {
                0 => {
                    changed.evidence.resource_kind = match changed.evidence.resource_kind {
                        ResourceKind::Table => ResourceKind::SecondaryIndex,
                        ResourceKind::SecondaryIndex => ResourceKind::Table,
                    };
                }
                1 => {
                    changed.evidence.billing_mode = match changed.evidence.billing_mode {
                        BillingMode::ProvisionedOnly => BillingMode::OnDemand,
                        BillingMode::OnDemand => BillingMode::ProvisionedOnly,
                    };
                }
                2 => {
                    changed.evidence.observations_available =
                        !changed.evidence.observations_available;
                }
                3 => {
                    changed.evidence.lookback_hours = Some(337);
                }
                4 => {
                    changed.evidence.observed_read_units = Some(1);
                }
                5 => {
                    changed.evidence.table_read_units =
                        Some(changed.evidence.table_read_units.map_or(1, |value| value + 1));
                }
                6 => {
                    changed.evidence.age_days = 46;
                }
                7 => {
                    changed.evidence.read_capacity_unit_hours = Some(quantity + 1);
                }
                8 => {
                    changed.evidence.write_capacity_unit_hours = Some(1);
                }
                9 => {
                    changed.evidence.index_identity = Some(
                        changed
                            .evidence
                            .index_identity
                            .map_or([0xA5; 32], |mut identity| {
                                if let Some(first) = identity.first_mut() {
                                    *first ^= 1;
                                }
                                identity
                            }),
                    );
                }
                _ => {
                    changed.evidence.deployed_resource_digest = Some(
                        changed
                            .evidence
                            .deployed_resource_digest
                            .map_or([0xA5; 32], |mut digest| {
                                if let Some(first) = digest.first_mut() {
                                    *first ^= 1;
                                }
                                digest
                            }),
                    );
                }
            }
            let assessment = assess_dynamodb(
                &view,
                &request(vec![changed], DynamoDbRates::unpriced()),
            );

            prop_assert_eq!(assessment.items().len(), 1);
            prop_assert_eq!(assessment.items().first().map(|item| item.check), Some(check));
            prop_assert_eq!(
                assessment.items().first().map(|item| item.classification),
                Some(Classification::NotAssessed(NotAssessedReason::InvalidBinding))
            );
            prop_assert!(assessment.publication().is_empty());
            prop_assert_eq!(assessment.priced_total_monthly_savings(), 0);
            }
        }
    }
}

#[test]
fn duplicate_evidence_yields_one_item_per_subject_and_check() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(10_000);
    let input = table_input("tb-0dup1234", 100);
    let request = DynamoDbRequest {
        inputs: vec![input.clone(), input.clone(), input.clone()],
        rates,
        policy,
    };
    let assessment = assess_against(&request, &[input]);
    assert_eq!(assessment.items().len(), 1);
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    assert_eq!(
        at(assessment.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn batch_preserves_independent_ids_without_scalar_rate_authority() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(10_000);
    let table = table_input("tb-0abc1234", 100);
    let index = index_input_named("tb-0abc1234", 200, "gsi-independent");
    let request = DynamoDbRequest {
        inputs: vec![table, index],
        rates,
        policy,
    };
    let assessment = assess_against(
        &request,
        &[request.inputs[0].clone(), request.inputs[1].clone()],
    );
    assert_eq!(assessment.items().len(), 2);
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    assert!(assessment.items().iter().all(|item| {
        item.classification == Classification::NotAssessed(NotAssessedReason::MissingRate)
    }));
}

#[test]
fn scalar_rates_without_quote_authority_never_publish() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(10_000);
    let valid_input = table_input("tb-0abc1234", 100);
    let independent_authority = table_input("tb-0abc1234", 100);
    let valid = assess_against(
        &DynamoDbRequest {
            inputs: vec![valid_input.clone()],
            rates,
            policy,
        },
        &[independent_authority.clone()],
    );
    assert!(valid.publication().is_empty());
    assert_eq!(valid.priced_total_monthly_savings(), 0);
    assert_eq!(
        at(valid.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let adverse = assess_authoritative(&DynamoDbRequest {
        inputs: vec![table_input("tb-0abc1234", 100)],
        rates: DynamoDbRates::unpriced(),
        policy,
    });
    assert_eq!(adverse.publication().len(), 0);
    assert_eq!(adverse.priced_total_monthly_savings(), 0);
    assert_eq!(
        at(adverse.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let recovered = assess_against(
        &DynamoDbRequest {
            inputs: vec![valid_input],
            rates,
            policy,
        },
        &[independent_authority],
    );
    assert!(recovered.publication().is_empty());
    assert_eq!(recovered.priced_total_monthly_savings(), 0);
    assert_eq!(
        at(recovered.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn mismatched_metric_commitment_cannot_price_and_recovery_republishes() {
    let rates = DynamoDbRates::resolved(10_000);
    let valid = table_input("tb-0commit123", 100);
    let finding = match consumer::dynamodb_finding_for_input(&valid) {
        Ok(finding) => finding,
        Err(_) => panic!("bound finding"),
    };
    let keys = [valid.binding.resource.clone()];
    let findings = [&finding];
    let view = match consumer::view_for(&findings, &keys) {
        Ok(view) => view,
        Err(_) => panic!("bound view"),
    };

    assert!(
        DynamoDbInput::from_finding(
            CheckId::IdleProvisionedTable,
            DynamoDbEvidence {
                deployed_resource_digest: None,
                ..valid.evidence
            },
            match view.findings().next() {
                Some(finding) => finding,
                None => panic!("current finding"),
            },
        )
        .is_none()
    );
    let wrong_period_finding = match consumer::dynamodb_finding_with_reference(
        CheckId::IdleProvisionedTable.as_str().as_bytes(),
        "tb-0commit123",
        b"cur://dynamodb",
        AmountBasis::Gross { usd_micros: 1 },
        valid.binding.evidence_reference,
        valid.binding.period + 1,
    ) {
        Ok(finding) => finding,
        Err(_) => panic!("finding with changed period"),
    };
    let wrong_period_findings = [&wrong_period_finding];
    let wrong_period_view = match consumer::view_for(&wrong_period_findings, &keys) {
        Ok(view) => view,
        Err(_) => panic!("changed-period view remains structurally valid"),
    };
    let wrong_period_current = match wrong_period_view.findings().next() {
        Some(finding) => finding,
        None => panic!("changed-period finding"),
    };
    assert!(
        DynamoDbInput::from_finding(
            CheckId::IdleProvisionedTable,
            valid.evidence,
            wrong_period_current,
        )
        .is_none()
    );
    let mut foreign_evidence = valid.evidence;
    let foreign_account = match AccountId::parse("999999999999") {
        Ok(account) => account,
        Err(_) => panic!("foreign account"),
    };
    let foreign_resource = ResourceKey {
        account: foreign_account,
        region: valid.binding.resource.region.clone(),
        kind: valid.binding.resource.kind.clone(),
        id: valid.binding.resource.id.clone(),
    };
    foreign_evidence.deployed_resource_digest = Some(*foreign_resource.digest().as_bytes());
    let foreign_reference = match evidence_reference(
        &foreign_evidence,
        &foreign_resource,
        b"aws/999999999999",
        valid.binding.source.as_bytes(),
        valid.binding.period,
    ) {
        Some(reference) => reference,
        None => panic!("bound foreign finding commitment"),
    };
    let foreign_context = match EvidenceContext::known(Eligibility::Eligible, b"aws/999999999999") {
        Ok(context) => context,
        Err(_) => panic!("foreign scope"),
    };
    let foreign_envelope = match Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: foreign_context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    }) {
        Ok(envelope) => envelope,
        Err(_) => panic!("valid foreign envelope"),
    };
    let foreign_finding = match Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: CheckId::IdleProvisionedTable.as_str().as_bytes(),
        rule_version: b"1",
        subject_key: b"tb-0commit123",
        evidence_source: b"cur://dynamodb",
        evidence_reference: foreign_reference,
        period: valid.binding.period,
        envelope: foreign_envelope,
    }) {
        Ok(finding) => finding,
        Err(_) => panic!("foreign scoped finding"),
    };
    let foreign_keys = [foreign_resource.clone()];
    let foreign_findings = [&foreign_finding];
    let foreign_view = match consumer::view_for(&foreign_findings, &foreign_keys) {
        Ok(view) => view,
        Err(_) => panic!("foreign view remains structurally valid"),
    };
    assert!(
        DynamoDbInput::from_finding(
            CheckId::IdleProvisionedTable,
            valid.evidence,
            match foreign_view.findings().next() {
                Some(finding) => finding,
                None => panic!("foreign current finding"),
            },
        )
        .is_none()
    );
    let mut cross_resource = valid.clone();
    cross_resource.evidence.deployed_resource_digest = Some([99; 32]);
    let current_finding = match view.findings().next() {
        Some(finding) => finding,
        None => panic!("current finding"),
    };
    assert!(
        DynamoDbInput::from_finding(
            CheckId::IdleProvisionedTable,
            cross_resource.evidence,
            current_finding,
        )
        .is_none()
    );

    let published = assess_dynamodb(&view, &request(vec![valid.clone()], rates));
    assert!(published.publication().is_empty());
    assert_eq!(published.priced_total_monthly_savings(), 0);
    assert_eq!(
        at(published.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );

    let mut forged = valid.clone();
    forged.evidence.read_capacity_unit_hours = Some(101);
    let adverse = assess_dynamodb(&view, &request(vec![forged], rates));
    assert!(adverse.publication().is_empty());
    assert_eq!(adverse.priced_total_monthly_savings(), 0);
    assert_eq!(
        at(adverse.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    let mut active_metrics = valid.clone();
    active_metrics.evidence.observed_read_units = Some(1);
    let mismatched_signal = assess_dynamodb(&view, &request(vec![active_metrics], rates));
    assert!(mismatched_signal.publication().is_empty());
    assert!(current_recommendations(&view, &mismatched_signal).is_empty());
    assert_eq!(
        at(mismatched_signal.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );

    let mut active = table_input("tb-0active123", 100);
    active.evidence.observed_read_units = Some(1);
    active.binding = dynamodb_binding(
        CheckId::IdleProvisionedTable,
        "AWS::DynamoDB::Table",
        "tb-0active123",
        "cur://dynamodb",
        19,
        &mut active.evidence,
    );
    let active_finding = match consumer::dynamodb_finding_for_input(&active) {
        Ok(finding) => finding,
        Err(_) => panic!("active finding"),
    };
    let active_keys = [active.binding.resource.clone()];
    let active_findings = [&active_finding];
    let active_view = match consumer::view_for(&active_findings, &active_keys) {
        Ok(view) => view,
        Err(_) => panic!("active view"),
    };
    let active_assessment = assess_dynamodb(&active_view, &request(vec![active], rates));
    assert!(active_assessment.publication().is_empty());
    assert!(current_recommendations(&active_view, &active_assessment).is_empty());
    assert_eq!(
        at(active_assessment.items(), 0).classification,
        Classification::NotEligible
    );
    let recovered = assess_dynamodb(&view, &request(vec![valid], rates));
    assert!(recovered.publication().is_empty());
    assert_eq!(recovered.priced_total_monthly_savings(), 0);
    assert_eq!(
        at(recovered.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn invalid_binding_never_reaches_publication() {
    let policy = DynamoDbPolicy::default_policy();
    let rates = DynamoDbRates::resolved(10_000);
    let mut input = table_input("tb-0ghost000", 100);
    input.binding.resource = match resource_key("AWS::DynamoDB::Table", "tb-0ghost000") {
        Ok(resource) => resource,
        Err(_) => panic!("resource key"),
    };
    let request = DynamoDbRequest {
        inputs: vec![input],
        rates,
        policy,
    };
    let other = table_input("tb-0current123", 100);
    let assessment = assess_against(&request, &[other]);
    assert_eq!(assessment.publication().len(), 0);
    assert_eq!(
        at(assessment.items(), 0).classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
}

#[test]
fn fractional_micro_capacity_rate_truncates_after_sum() {
    let policy = DynamoDbPolicy {
        savings_threshold: 0,
        ..DynamoDbPolicy::default_policy()
    };
    let rates = DynamoDbRates::resolved(15_000);
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            table_ev(true, 100, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 150
        }
    );
    assert_eq!(
        classify(
            CheckId::IdleProvisionedTable,
            table_ev(true, 1, 45),
            policy,
            DynamoDbRates::resolved(1)
        ),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
}

#[test]
fn overflow_rejects_priced_publication_without_losing_observations() {
    let priced = |subject: &str, monthly_savings| {
        let input = table_input(subject, 1);
        DynamoDbResult {
            binding: input.binding,
            check: input.check,
            evidence: input.evidence,
            classification: Classification::Priced { monthly_savings },
        }
    };
    let rejected = super::consumer::assessment_from_items(vec![
        priced("first", i128::MAX),
        priced("second", 1),
    ]);
    assert!(rejected.publication().is_empty());
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    assert_eq!(rejected.items().len(), 2);
    assert!(rejected.items().iter().all(|item| item.classification
        == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)));
    let valid = super::consumer::assessment_from_items(vec![
        priced("first", i128::MAX - 1),
        priced("second", 1),
    ]);
    assert_eq!(valid.priced_total_monthly_savings(), i128::MAX);
    assert_eq!(valid.publication().len(), 2);
}
