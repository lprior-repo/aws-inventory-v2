#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    proof fn decoder_root_consistency_matches_production_spec(
        is_green: bool,
        section_count: usize,
        rejected: bool,
        unknown_state: bool,
        sections_green: bool,
    )
        ensures
            super::decision::decoder_root_consistent_spec(
                is_green,
                section_count,
                rejected,
                unknown_state,
                sections_green,
            ) == ((!is_green || (section_count > 0 && !rejected && !unknown_state))
                && (is_green == (!rejected && section_count > 0 && sections_green))),
    {
    }

    proof fn production_schema_gate_is_exact(version: u64)
        ensures
            super::decision::schema_version_supported(version)
                == (version == super::decision::SUPPORTED_VERSION),
    {
    }
}

#[cfg(test)]
mod source_contracts {
    use super::super::{CoverageState, JsonError, decode, encode};
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        Finding, ReasonCode,
    };
    use crate::evidence::view::ViewBuilder;
    use crate::evidence::view::{
        ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, ScopeExplanation,
        ScopeOutcomeEvidence, SectionInput, SectionStatus,
    };
    use inventory_core::inventory::{
        AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
        ServiceId,
    };
    use serde_json::{Map, Value};

    fn empty_json() -> String {
        let view = ViewBuilder::new().finish();
        encode(&view).expect("encoding valid empty view")
    }

    fn partial_json() -> String {
        let key = ResourceKey {
            account: AccountId::parse("123456789012").unwrap(),
            region: Region::parse("us-east-1").unwrap(),
            kind: Kind::parse("AWS::EC2::Instance").unwrap(),
            id: ResourceId::parse("i-0abc1234").unwrap(),
        };
        let scope = ScopeKey::new(
            AccountId::parse("123456789012").unwrap(),
            Region::parse("us-east-1").unwrap(),
            ServiceId::parse("ec2").unwrap(),
            OperationId::parse("DescribeInstances").unwrap(),
            Some(key.clone()),
        )
        .unwrap();
        let source = b"cur://account/period";
        let context = EvidenceContext::known(Eligibility::Eligible, b"aws/account-a").unwrap();
        let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context,
            coverage_class: CoverageClass::Partial,
            reason_code: ReasonCode::PartialCoverage,
            observed_at_ms: 1_735_689_600_000,
            confidence_permille: 900,
            amount_basis: AmountBasis::Gross {
                usd_micros: 125_000_000,
            },
        })
        .unwrap();
        let finding = Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"2",
            subject_key: b"i-0abc1234",
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes([17; 32]),
            period: 17,
            envelope,
        })
        .unwrap();
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            source,
        )];
        let scopes = [ScopeOutcomeEvidence::new(
            &scope,
            ScopeOutcome::Partial,
            source,
        )];
        let explanations = [ScopeExplanation::new(
            ScopeOutcome::Partial,
            &scope,
            source,
            b"coverage is partial",
        )];
        let mut builder = ViewBuilder::new();
        builder
            .add_section(SectionInput {
                id: "cost",
                status: SectionStatus::Partial,
                findings: &[&finding],
                eligible_resources: ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Known { expected: 1 },
                scope_outcomes: &scopes,
                source_links: &[(&key, source)],
                scope_explanations: &explanations,
                observed_at_ms: 1_735_689_600_000,
            })
            .unwrap();
        let view = builder.finish();
        encode(&view).expect("encoding partial assessment view")
    }

    #[test]
    fn empty_view_keeps_explicit_empty_coverage_on_round_trip() {
        let encoded = empty_json();
        let decoded = decode(&encoded).expect("decoding encoded empty view");
        assert_eq!(decoded.coverage_state(), &CoverageState::Empty);
        assert!(decoded.sections().is_empty());
        assert!(decoded.historical_sections().is_empty());
        assert!(!decoded.is_green());
    }

    #[test]
    fn unknown_coverage_state_cannot_claim_green_and_recovers() {
        let mut document: Value = serde_json::from_str(&partial_json()).unwrap();
        let section = &mut document["sections"][0];
        section["status"] = "complete".into();
        section["is_green"] = true.into();
        section["coverage_complete"] = true.into();
        section["coverage"]["scopes"][0]["outcome"] = "complete".into();
        section["coverage"]["complete_scopes"] = 1.into();
        section["coverage"]["partial_scopes"] = 0.into();
        section["coverage"]["explanations"] = serde_json::json!([]);
        section["findings"][0]["envelope"]["coverage"] = "fresh".into();
        section["findings"][0]["envelope"]["reason"] = "none".into();
        section["findings"][0]["envelope"]["next_action"] = "assess".into();
        section["findings"][0]["provenance"][0]["observation"]["coverage"] = "fresh".into();
        section["findings"][0]["provenance"][0]["observation"]["reason"] = "none".into();
        section["findings"][0]["provenance"][0]["observation"]["next_action"] = "assess".into();
        document["coverage_state"] = "future_complete".into();
        document["is_green"] = true.into();

        assert_eq!(
            decode(&document.to_string()),
            Err(JsonError::InvalidField("is_green")),
        );
        document["coverage_state"] = "reported".into();
        let decoded = decode(&document.to_string()).unwrap();
        assert!(decoded.is_green());
        assert_eq!(decoded.coverage_state(), &CoverageState::Reported);
    }

    #[test]
    fn findings_and_partial_coverage_round_trip_losslessly() {
        let mut document: serde_json::Value = serde_json::from_str(&partial_json()).unwrap();
        document["future_extension"] = serde_json::json!({"state": "preserved"});
        document["coverage_state"] = serde_json::json!("future_partial");
        let input = document.to_string();
        let decoded = decode(&input).expect("decoding compatible extension values");
        assert_eq!(
            decoded.coverage_state(),
            &CoverageState::Unknown("future_partial".to_owned()),
        );
        assert_eq!(decoded.sections().len(), 1);
        let section = &decoded.sections()[0];
        assert_eq!(section["findings"][0]["rule_id"][0], 97);
        assert_eq!(section["coverage"]["scopes"][0]["outcome"], "partial");
        assert_eq!(section["coverage"]["eligible_resources"]["state"], "known");
        assert_eq!(
            decoded.extensions().get("future_extension"),
            Some(&serde_json::json!({"state": "preserved"})),
        );
        let round_trip_text = decoded.clone().into_json_string().unwrap();
        let round_trip = decode(&round_trip_text).unwrap();
        assert_eq!(
            round_trip.coverage_state(),
            &CoverageState::Unknown("future_partial".to_owned()),
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&round_trip_text).unwrap(),
            document,
        );
    }

    #[test]
    fn unreadable_envelope_confidence_matches_constructor_invariant() {
        let mut document: Value = serde_json::from_str(&partial_json()).unwrap();
        {
            let envelope = &mut document["sections"][0]["findings"][0]["envelope"];
            envelope["coverage"] = "unreadable".into();
            envelope["reason"] = "source_unreadable".into();
            envelope["next_action"] = "restore_access".into();
            envelope["confidence_permille"] = 999.into();
            envelope["amount_basis"] =
                serde_json::json!({"state": "uncertain", "usd_micros": 125_000_000});
        }
        let envelope = document["sections"][0]["findings"][0]["envelope"].clone();
        document["sections"][0]["findings"][0]["provenance"][0]["observation"] = envelope;
        assert!(decode(&document.to_string()).is_ok());

        document["sections"][0]["findings"][0]["envelope"]["confidence_permille"] = 1000.into();
        let envelope = document["sections"][0]["findings"][0]["envelope"].clone();
        document["sections"][0]["findings"][0]["provenance"][0]["observation"] = envelope;
        assert_eq!(
            decode(&document.to_string()),
            Err(JsonError::InvalidField("confidence_permille")),
        );
        document["sections"][0]["findings"][0]["envelope"]["confidence_permille"] = 999.into();
        let envelope = document["sections"][0]["findings"][0]["envelope"].clone();
        document["sections"][0]["findings"][0]["provenance"][0]["observation"] = envelope;
        assert!(decode(&document.to_string()).is_ok());
    }

    #[test]
    fn envelope_timestamps_must_fit_signed_constructor_range() {
        for provenance_boundary in [false, true] {
            let mut document: Value = serde_json::from_str(&partial_json()).unwrap();
            let envelope = if provenance_boundary {
                &mut document["sections"][0]["findings"][0]["provenance"][0]["observation"]
            } else {
                &mut document["sections"][0]["findings"][0]["envelope"]
            };
            envelope["observed_at_ms"] = u64::MAX.into();
            assert_eq!(
                decode(&document.to_string()),
                Err(JsonError::InvalidField("observed_at_ms")),
            );
            document["sections"][0]["findings"][0]["envelope"]["observed_at_ms"] =
                1_735_689_600_000_u64.into();
            let envelope = document["sections"][0]["findings"][0]["envelope"].clone();
            document["sections"][0]["findings"][0]["provenance"][0]["observation"] = envelope;
            assert!(decode(&document.to_string()).is_ok());
        }
    }

    #[test]
    fn unknown_denominator_nulls_are_accepted_and_preserved_canonically() {
        let mut document: Value = serde_json::from_str(&partial_json()).unwrap();
        let coverage = &mut document["sections"][0]["coverage"];
        coverage["eligible_resources"] = Value::Null;
        coverage["default_resources"] = Value::Null;
        coverage["expected_scopes"] = Value::Null;
        coverage["unknown_resources"] = 1.into();
        coverage["resources"][0]["eligibility"] = "future_eligibility".into();
        document["sections"][0]["coverage_complete"] = false.into();
        document["sections"][0]["findings"][0]["envelope"]["context"]["eligibility"] =
            "future_eligibility".into();
        document["sections"][0]["findings"][0]["provenance"][0]["observation"]["context"]["eligibility"] =
            "future_eligibility".into();
        document["sections"][0]["findings"][0]["envelope"]["next_action"] =
            "future_next_action".into();
        document["sections"][0]["findings"][0]["provenance"][0]["observation"]["next_action"] =
            "future_next_action".into();
        let decoded = decode(&document.to_string()).unwrap();
        let section = decoded.sections().first().unwrap();
        assert!(section["coverage"]["eligible_resources"].is_null());
        assert!(section["coverage"]["default_resources"].is_null());
        assert!(section["coverage"]["expected_scopes"].is_null());
        let normalized = decoded.into_json_string().unwrap();
        let normalized: Value = serde_json::from_str(&normalized).unwrap();
        assert!(normalized["sections"][0]["coverage"]["eligible_resources"].is_null());
        assert!(normalized["sections"][0]["coverage"]["default_resources"].is_null());
        assert!(normalized["sections"][0]["coverage"]["expected_scopes"].is_null());

        let mut legacy = document.clone();
        let coverage = &mut legacy["sections"][0]["coverage"];
        coverage["eligible_resources"] = serde_json::json!({"state": "unknown"});
        coverage["default_resources"] = serde_json::json!({"state": "unknown"});
        coverage["expected_scopes"] = serde_json::json!({"state": "unknown"});
        let decoded = decode(&legacy.to_string()).unwrap();
        for field in ["eligible_resources", "default_resources", "expected_scopes"] {
            assert!(decoded.sections()[0]["coverage"][field].is_null());
        }
        let normalized: Value = serde_json::from_str(&decoded.into_json_string().unwrap()).unwrap();
        for field in ["eligible_resources", "default_resources", "expected_scopes"] {
            assert!(normalized["sections"][0]["coverage"][field].is_null());
        }
    }

    #[test]
    fn known_expected_scopes_uses_its_exact_two_field_shape() {
        let input = partial_json();
        let document: Value = serde_json::from_str(&input).unwrap();
        let expected = &document["sections"][0]["coverage"]["expected_scopes"];
        assert_eq!(expected.as_object().map(Map::len), Some(2));
        assert_eq!(expected["state"], "known");
        assert_eq!(expected["expected"], 1);
        let resources = &document["sections"][0]["coverage"]["eligible_resources"];
        assert_eq!(resources.as_object().map(Map::len), Some(3));
        assert_eq!(resources["eligible"], 1);
        assert_eq!(resources["observed"], 1);
        assert!(decode(&input).is_ok());
    }

    #[test]
    fn denominator_shape_validation_rejects_missing_or_extra_fields() {
        let mut document: Value = serde_json::from_str(&partial_json()).unwrap();
        let expected = document["sections"][0]["coverage"]["expected_scopes"].take();
        document["sections"][0]["coverage"]["expected_scopes"] =
            serde_json::json!({"state": "known"});
        assert!(matches!(
            decode(&document.to_string()),
            Err(JsonError::InvalidField("expected_scopes")),
        ));

        document["sections"][0]["coverage"]["expected_scopes"] = serde_json::json!({
            "state": "known",
            "expected": 1,
            "unexpected": 0,
        });
        assert!(matches!(
            decode(&document.to_string()),
            Err(JsonError::InvalidField("expected_scopes")),
        ));

        document["sections"][0]["coverage"]["expected_scopes"] = expected;
        document["sections"][0]["coverage"]["eligible_resources"] = serde_json::json!({
            "state": "known",
            "eligible": 1,
            "observed": 1,
            "unexpected": 0,
        });
        assert!(matches!(
            decode(&document.to_string()),
            Err(JsonError::InvalidField("eligible_resources")),
        ));
    }

    #[test]
    fn coverage_denominators_and_counts_match_their_evidence_rows() {
        let valid: Value = serde_json::from_str(&partial_json()).unwrap();
        assert!(decode(&valid.to_string()).is_ok());

        let mut document = valid.clone();
        document["sections"][0]["coverage"]["resources"][0]["observed"] = false.into();
        assert!(matches!(
            decode(&document.to_string()),
            Err(JsonError::InvalidField("eligible_resources")),
        ));

        let mut document = valid.clone();
        document["sections"][0]["coverage"]["default_resources"]["eligible"] = 1.into();
        assert!(matches!(
            decode(&document.to_string()),
            Err(JsonError::InvalidField("default_resources")),
        ));

        let mut document = valid.clone();
        document["sections"][0]["coverage"]["complete_scopes"] = 1.into();
        assert!(matches!(
            decode(&document.to_string()),
            Err(JsonError::InvalidField("complete_scopes")),
        ));
        let mut document = valid.clone();
        document["sections"][0]["coverage"]["expected_scopes"]["expected"] = 0.into();
        assert!(matches!(
            decode(&document.to_string()),
            Err(JsonError::InvalidField("expected_scopes")),
        ));

        let mut document = valid.clone();
        document["sections"][0]["coverage"]["eligible_resources"]["eligible"] = 2.into();
        assert!(matches!(
            decode(&document.to_string()),
            Err(JsonError::InvalidField("eligible_resources")),
        ));

        let mut document = valid.clone();
        document["sections"][0]["coverage"]["partial_scopes"] = 0.into();
        assert!(matches!(
            decode(&document.to_string()),
            Err(JsonError::InvalidField("partial_scopes")),
        ));

        let mut document = valid;
        document["sections"][0]["coverage"]["unknown_resources"] = 1.into();
        assert!(matches!(
            decode(&document.to_string()),
            Err(JsonError::InvalidField("unknown_resources")),
        ));
    }

    #[test]
    fn future_eligibility_and_outcome_values_remain_unknown_and_consistent() {
        let mut document: Value = serde_json::from_str(&partial_json()).unwrap();
        let coverage = &mut document["sections"][0]["coverage"];
        coverage["eligible_resources"] = Value::Null;
        coverage["default_resources"] = Value::Null;
        coverage["expected_scopes"] = Value::Null;
        coverage["unknown_resources"] = 1.into();
        coverage["resources"][0]["eligibility"] = "future_eligibility".into();
        coverage["scopes"][0]["outcome"] = "future_outcome".into();
        coverage["complete_scopes"] = 0.into();
        coverage["partial_scopes"] = 0.into();
        coverage["unknown_scopes"] = 1.into();
        coverage["explanations"] = serde_json::json!([{
            "scope": coverage["scopes"][0]["scope"].clone(),
            "outcome": "future_outcome",
            "evidence_source": coverage["scopes"][0]["evidence_source"].clone(),
            "explanation": [1],
        }]);
        document["sections"][0]["coverage_complete"] = false.into();
        document["sections"][0]["findings"][0]["envelope"]["context"]["eligibility"] =
            "future_eligibility".into();
        document["sections"][0]["findings"][0]["provenance"][0]["observation"]["context"]["eligibility"] =
            "future_eligibility".into();
        document["sections"][0]["findings"][0]["envelope"]["next_action"] =
            "future_next_action".into();
        document["sections"][0]["findings"][0]["provenance"][0]["observation"]["next_action"] =
            "future_next_action".into();

        let decoded = decode(&document.to_string()).unwrap();
        let coverage = &decoded.sections()[0]["coverage"];
        assert_eq!(
            coverage["resources"][0]["eligibility"],
            "future_eligibility"
        );
        assert_eq!(coverage["scopes"][0]["outcome"], "future_outcome");
        assert_eq!(coverage["unknown_resources"], 1);
        assert!(coverage["eligible_resources"].is_null());
        assert!(coverage["default_resources"].is_null());
        assert!(coverage["expected_scopes"].is_null());
        assert_eq!(
            decoded.sections()[0]["findings"][0]["envelope"]["next_action"],
            "future_next_action",
        );
        assert_eq!(
            decoded.sections()[0]["findings"][0]["provenance"][0]["observation"]["next_action"],
            "future_next_action",
        );
        let round_trip = decode(&decoded.clone().into_json_string().unwrap()).unwrap();
        let round_trip_coverage = &round_trip.sections()[0]["coverage"];
        assert_eq!(
            round_trip_coverage["resources"][0]["eligibility"],
            "future_eligibility"
        );
        assert_eq!(
            round_trip_coverage["scopes"][0]["outcome"],
            "future_outcome"
        );
        assert_eq!(
            round_trip.sections()[0]["findings"][0]["envelope"]["next_action"],
            "future_next_action",
        );
        assert_eq!(
            round_trip.sections()[0]["findings"][0]["provenance"][0]["observation"]["next_action"],
            "future_next_action",
        );
        assert_eq!(coverage["unknown_scopes"], 1);
    }

    #[test]
    fn complete_status_and_green_flag_must_agree_through_json_round_trip() {
        let mut document: Value = serde_json::from_str(&partial_json()).unwrap();
        let section = &mut document["sections"][0];
        section["status"] = "complete".into();
        section["is_green"] = true.into();
        section["coverage_complete"] = true.into();
        section["coverage"]["scopes"][0]["outcome"] = "complete".into();
        section["coverage"]["complete_scopes"] = 1.into();
        section["coverage"]["partial_scopes"] = 0.into();
        section["coverage"]["explanations"] = serde_json::json!([]);
        section["findings"][0]["envelope"]["coverage"] = "fresh".into();
        section["findings"][0]["envelope"]["reason"] = "none".into();
        section["findings"][0]["envelope"]["next_action"] = "assess".into();
        section["findings"][0]["provenance"][0]["observation"]["coverage"] = "fresh".into();
        section["findings"][0]["provenance"][0]["observation"]["reason"] = "none".into();
        section["findings"][0]["provenance"][0]["observation"]["next_action"] = "assess".into();
        document["is_green"] = true.into();

        let decoded = decode(&document.to_string()).expect("decoding complete report");
        assert!(decoded.is_green());
        assert!(
            decoded.sections()[0]["coverage_complete"]
                .as_bool()
                .unwrap()
        );
        let encoded = decoded
            .into_json_string()
            .expect("re-encoding complete report");
        let round_trip = decode(&encoded).expect("decoding re-encoded complete report");
        assert!(round_trip.is_green());

        let mut inconsistent = document.clone();
        inconsistent["sections"][0]["is_green"] = false.into();
        inconsistent["is_green"] = false.into();
        assert!(matches!(
            decode(&inconsistent.to_string()),
            Err(JsonError::InvalidField("is_green")),
        ));

        let mut forged = document;
        forged["sections"][0]["status"] = "unavailable".into();
        forged["sections"][0]["is_green"] = true.into();
        assert!(matches!(
            decode(&forged.to_string()),
            Err(JsonError::InvalidField("is_green")),
        ));
    }

    #[test]
    fn failed_and_unobserved_scope_outcomes_keep_distinct_coverage_counts() {
        let mut failed: Value = serde_json::from_str(&partial_json()).unwrap();
        let failed_coverage = &mut failed["sections"][0]["coverage"];
        failed_coverage["scopes"][0]["outcome"] = "failed".into();
        failed_coverage["partial_scopes"] = 0.into();
        failed_coverage["unavailable_scopes"] = 1.into();
        failed_coverage["explanations"] = serde_json::json!([{
            "scope": failed_coverage["scopes"][0]["scope"].clone(),
            "outcome": "failed",
            "evidence_source": failed_coverage["scopes"][0]["evidence_source"].clone(),
            "explanation": [1],
        }]);
        failed["sections"][0]["coverage_complete"] = false.into();
        let decoded_failed = decode(&failed.to_string()).expect("failed scope is unavailable");
        assert_eq!(
            decoded_failed.sections()[0]["coverage"]["unavailable_scopes"],
            1,
        );
        assert_eq!(
            decoded_failed.sections()[0]["coverage"]["unknown_scopes"],
            0
        );

        let mut unobserved = failed;
        let unobserved_coverage = &mut unobserved["sections"][0]["coverage"];
        unobserved_coverage["scopes"][0]["outcome"] = "unobserved".into();
        unobserved_coverage["unavailable_scopes"] = 0.into();
        unobserved_coverage["unknown_scopes"] = 1.into();
        unobserved_coverage["explanations"][0]["outcome"] = "unobserved".into();
        let decoded_unobserved =
            decode(&unobserved.to_string()).expect("unobserved scope is unknown");
        assert_eq!(
            decoded_unobserved.sections()[0]["coverage"]["unavailable_scopes"],
            0,
        );
        assert_eq!(
            decoded_unobserved.sections()[0]["coverage"]["unknown_scopes"],
            1
        );
    }

    #[test]
    fn unavailable_section_with_empty_coverage_round_trips() {
        let mut builder = ViewBuilder::new();
        builder
            .add_section(SectionInput {
                id: "empty",
                status: SectionStatus::Unavailable,
                findings: &[],
                eligible_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &[],
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &[],
                scope_explanations: &[],
                observed_at_ms: 0,
            })
            .unwrap();
        let encoded = encode(&builder.finish()).unwrap();
        let decoded = decode(&encoded).unwrap();
        assert_eq!(decoded.sections().len(), 1);
        assert!(
            decoded.sections()[0]["coverage"]["resources"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(
            decoded.sections()[0]["coverage"]["scopes"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(
            decoded.sections()[0]["coverage_complete"]
                .as_bool()
                .unwrap()
        );
        assert!(!decoded.sections()[0]["is_green"].as_bool().unwrap());
    }

    #[test]
    fn duplicate_fields_are_rejected_at_root_and_nested_levels() {
        let duplicate_root = r#"{"schema_version":1,"schema_version":1,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[]}"#;
        assert!(matches!(decode(duplicate_root), Err(JsonError::Serde(_)),));
        let duplicate_escaped_root = r#"{"schema_version":1,"schema\u005fversion":1,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[]}"#;
        assert!(matches!(
            decode(duplicate_escaped_root),
            Err(JsonError::Serde(_)),
        ));

        let duplicate_denominator = r#"{"schema_version":1,"coverage_state":"reported","is_green":false,"sections":[{"id":"x","status":"partial","observed_at_ms":0,"is_green":false,"coverage_complete":false,"findings":[],"source_links":[],"coverage":{"eligible_resources":{"state":"known","eligible":1,"observed":1},"default_resources":{"state":"known","eligible":0,"observed":0},"expected_scopes":{"state":"known","expected":1,"expected":1},"unknown_resources":0,"complete_scopes":0,"partial_scopes":0,"unavailable_scopes":0,"unknown_scopes":0,"resources":[],"scopes":[],"explanations":[]}}],"historical_sections":[]}"#;
        assert!(matches!(
            decode(duplicate_denominator),
            Err(JsonError::Serde(_)),
        ));
    }

    #[test]
    fn decoder_rejects_unsupported_version_after_a_successful_decode() {
        assert!(decode(&empty_json()).is_ok());
        let unsupported = r#"{"coverage_state":"empty","historical_sections":[],"is_green":false,"schema_version":2,"sections":[]}"#;
        assert!(matches!(
            decode(unsupported),
            Err(JsonError::UnsupportedSchemaVersion { version: 2 }),
        ));
    }
}
