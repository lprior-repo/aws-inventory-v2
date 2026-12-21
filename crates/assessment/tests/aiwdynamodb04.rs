use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::waste::wdynamodb04::{
    CheckId, Classification, DynamoDbEvidence, DynamoDbObservation, NotAssessedReason, Policy,
    ResourceKind, dynamodb_evidence_reference, encode_dynamodb_report, recommendations_for_view,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use serde_json::Value;

const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const SOURCE: &[u8] = b"aws/dynamodb";

type TestResult<T> = Result<T, String>;

macro_rules! expect_eq {
    ($actual:expr, $expected:expr $(,)?) => {{
        let actual = &$actual;
        let expected = &$expected;
        if actual != expected {
            return Err(format!(
                "{}:{}: expected {expected:?}, got {actual:?}",
                file!(),
                line!()
            ));
        }
    }};
}

macro_rules! expect {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(format!("{}:{}: condition was false", file!(), line!()));
        }
    }};
}

#[derive(Clone, Copy)]
struct Case {
    check: CheckId,
    kind: &'static str,
    subject: &'static str,
    evidence_byte: u8,
    period: u64,
    valid: DynamoDbEvidence,
    below: DynamoDbEvidence,
    above: DynamoDbEvidence,
    missing_signal: DynamoDbEvidence,
    missing_interval: DynamoDbEvidence,
    incomplete_scope: DynamoDbEvidence,
    counterexample: DynamoDbEvidence,
    expected: Classification,
}

fn context_error(context: &str, error: impl std::fmt::Debug) -> String {
    format!("{context}: {error:?}")
}

fn replica(latency: i128, interval: i128) -> DynamoDbEvidence {
    DynamoDbEvidence {
        resource_kind: ResourceKind::GlobalTable,
        observed_interval_ms: Some(interval),
        dependency_scope_complete: true,
        replica_count: Some(2),
        replication_latency_ms: Some(latency),
        stream_enabled: None,
        active_consumer_count: None,
        iterator_age_ms: None,
    }
}

fn stream(age: i128, interval: i128) -> DynamoDbEvidence {
    DynamoDbEvidence {
        resource_kind: ResourceKind::Stream,
        observed_interval_ms: Some(interval),
        dependency_scope_complete: true,
        replica_count: None,
        replication_latency_ms: None,
        stream_enabled: Some(true),
        active_consumer_count: Some(0),
        iterator_age_ms: Some(age),
    }
}

fn cases(policy: Policy) -> [Case; 2] {
    let replica_valid = replica(policy.stale_latency_ms(), policy.lookback_ms());
    let mut replica_missing_signal = replica_valid;
    replica_missing_signal.replication_latency_ms = None;
    let mut replica_missing_interval = replica_valid;
    replica_missing_interval.observed_interval_ms = None;
    let mut replica_incomplete_scope = replica_valid;
    replica_incomplete_scope.dependency_scope_complete = false;
    let mut replica_counterexample = replica_valid;
    replica_counterexample.replica_count = Some(1);

    let stream_valid = stream(policy.stream_retention_ms(), policy.lookback_ms());
    let mut stream_missing_signal = stream_valid;
    stream_missing_signal.iterator_age_ms = None;
    let mut stream_missing_interval = stream_valid;
    stream_missing_interval.observed_interval_ms = None;
    let mut stream_incomplete_scope = stream_valid;
    stream_incomplete_scope.dependency_scope_complete = false;
    let mut stream_counterexample = stream_valid;
    stream_counterexample.active_consumer_count = Some(1);

    [
        Case {
            check: CheckId::StaleGlobalReplica,
            kind: "AWS::DynamoDB::GlobalTable",
            subject: "global-table-1",
            evidence_byte: 41,
            period: 31,
            valid: replica_valid,
            below: replica(
                policy.stale_latency_ms().saturating_sub(1),
                policy.lookback_ms(),
            ),
            above: replica(
                policy.stale_latency_ms().saturating_add(1),
                policy.lookback_ms(),
            ),
            missing_signal: replica_missing_signal,
            missing_interval: replica_missing_interval,
            incomplete_scope: replica_incomplete_scope,
            counterexample: replica_counterexample,
            expected: Classification::ReviewReplica,
        },
        Case {
            check: CheckId::UnconsumedStreamRetention,
            kind: "AWS::DynamoDB::Table",
            subject: "stream-table-1",
            evidence_byte: 42,
            period: 32,
            valid: stream_valid,
            below: stream(
                policy.stream_retention_ms().saturating_sub(1),
                policy.lookback_ms(),
            ),
            above: stream(
                policy.stream_retention_ms().saturating_add(1),
                policy.lookback_ms(),
            ),
            missing_signal: stream_missing_signal,
            missing_interval: stream_missing_interval,
            incomplete_scope: stream_incomplete_scope,
            counterexample: stream_counterexample,
            expected: Classification::ReviewStream,
        },
    ]
}

fn finding(case: &Case) -> TestResult<Finding> {
    finding_with_evidence(case, case.valid)
}

fn finding_with_evidence(case: &Case, evidence: DynamoDbEvidence) -> TestResult<Finding> {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")
            .map_err(|error| context_error("evidence context", error))?,
        CoverageClass::NoCoverage,
        ReasonCode::FieldAbsent,
        OBSERVED_AT_MS,
        1000,
        AmountBasis::Absent,
    )
    .map_err(|error| context_error("hygiene envelope", error))?;
    Finding::new(
        case.check.as_str().as_bytes(),
        b"1",
        case.subject.as_bytes(),
        SOURCE,
        dynamodb_evidence_reference(
            case.check,
            &resource(case)?,
            evidence,
            case.period,
            OBSERVED_AT_MS,
        ),
        case.period,
        envelope,
    )
    .map_err(|error| context_error("deployed finding", error))
}

fn resource(case: &Case) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")
            .map_err(|error| context_error("account", error))?,
        region: Region::parse("us-east-1").map_err(|error| context_error("region", error))?,
        kind: Kind::parse(case.kind).map_err(|error| context_error("resource kind", error))?,
        id: ResourceId::parse(case.subject).map_err(|error| context_error("resource id", error))?,
    })
}

fn observation(
    case: &Case,
    resource: &ResourceKey,
    evidence: DynamoDbEvidence,
) -> DynamoDbObservation {
    DynamoDbObservation {
        check: case.check,
        resource: resource.clone(),
        evidence,
        evidence_reference: dynamodb_evidence_reference(
            case.check,
            resource,
            evidence,
            case.period,
            OBSERVED_AT_MS,
        ),
        period: case.period,
        observed_at_ms: OBSERVED_AT_MS,
    }
}

fn view<'a>(
    findings: &'a [Finding],
    resources: &'a [ResourceKey],
) -> TestResult<AssessmentView<'a>> {
    if findings.len() != resources.len() {
        return Err("finding/resource fixture length mismatch".to_owned());
    }
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let coverage = resources
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE))
        .collect::<Vec<_>>();
    let source_links = resources
        .iter()
        .map(|key| (key, SOURCE))
        .collect::<Vec<_>>();
    let bindings = finding_refs
        .iter()
        .copied()
        .zip(resources.iter())
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect::<Vec<_>>();
    let count =
        u32::try_from(findings.len()).map_err(|error| context_error("finding count", error))?;
    let mut builder = ViewBuilder::new();
    builder
        .add_section_with_finding_resources(
            SectionInput {
                id: "dynamodb-waste",
                status: SectionStatus::Partial,
                findings: &finding_refs,
                eligible_resources: ResourceDenominator::Known {
                    eligible: count,
                    observed: count,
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
                observed_at_ms: OBSERVED_AT_MS,
            },
            &bindings,
        )
        .map_err(|error| context_error("deployed view", error))?;
    Ok(builder.finish())
}

fn field<'a>(value: &'a Value, key: &str) -> TestResult<&'a Value> {
    value
        .get(key)
        .ok_or_else(|| format!("published field {key} missing"))
}

fn string_field<'a>(value: &'a Value, key: &str) -> TestResult<&'a str> {
    field(value, key)?
        .as_str()
        .ok_or_else(|| format!("published field {key} is not a string"))
}

fn published_items(report: &Value) -> TestResult<&[Value]> {
    field(report, "dynamodb_hygiene")?
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "published hygiene array missing".to_owned())
}

fn parse_report(encoded: &str) -> TestResult<Value> {
    serde_json::from_str(encoded).map_err(|error| context_error("report JSON", error))
}

fn assert_json_number(value: &Value, key: &str, expected: Option<i128>) -> TestResult<()> {
    let actual = field(value, key)?;
    match expected {
        Some(expected) => {
            let expected = i64::try_from(expected).map_err(|error| context_error(key, error))?;
            expect_eq!(actual.as_i64(), Some(expected));
        }
        None => expect!(actual.is_null()),
    }
    Ok(())
}

fn assert_accepted(
    view: &AssessmentView<'_>,
    case: &Case,
    resource: &ResourceKey,
    evidence: DynamoDbEvidence,
    policy: Policy,
) -> TestResult<Value> {
    let observation = observation(case, resource, evidence);
    let observations = [observation];
    let recommendations = recommendations_for_view(view, &observations, policy)
        .map_err(|error| context_error("accepted recommendations", error))?;
    expect_eq!(recommendations.len(), 1);
    let recommendation = recommendations
        .first()
        .ok_or_else(|| "accepted recommendation missing".to_owned())?;
    expect_eq!(recommendation.check, case.check);
    expect_eq!(recommendation.finding.resource(), resource);
    expect_eq!(recommendation.finding.resource().id.as_str(), case.subject);
    expect_eq!(recommendation.finding.resource().kind.as_str(), case.kind);
    expect_eq!(recommendation.classification, case.expected);
    expect_eq!(recommendation.evidence, evidence);
    expect_eq!(recommendation.finding.amount_basis(), AmountBasis::Absent);
    expect_eq!(
        recommendation.unpriced_reason,
        NotAssessedReason::NoBillableQuantity
    );
    let finding = recommendation.finding.finding();
    expect_eq!(finding.rule_id(), case.check.as_str().as_bytes());
    expect_eq!(finding.evidence_source(), SOURCE);
    expect_eq!(
        finding.selected_provenance().evidence_reference(),
        dynamodb_evidence_reference(case.check, resource, evidence, case.period, OBSERVED_AT_MS,)
    );
    expect_eq!(
        finding.selected_provenance().observation().observed_at_ms(),
        OBSERVED_AT_MS
    );
    expect_eq!(finding.period(), case.period);

    let encoded = encode_dynamodb_report(view, &observations, policy)
        .map_err(|error| context_error("accepted report", error))?;
    let report = parse_report(&encoded)?;
    expect!(field(&report, "assessment")?.is_object());
    let items = published_items(&report)?;
    expect_eq!(items.len(), 1);
    let item = items
        .first()
        .ok_or_else(|| "accepted published item missing".to_owned())?;
    expect_eq!(string_field(item, "check_id")?, case.check.as_str());
    expect_eq!(string_field(item, "resource_kind")?, case.kind);
    expect_eq!(string_field(item, "resource_id")?, case.subject);
    expect_eq!(field(item, "period")?.as_u64(), Some(case.period));
    let published_classification = match case.check {
        CheckId::StaleGlobalReplica => "review_replica",
        CheckId::UnconsumedStreamRetention => "review_stream",
    };
    expect_eq!(
        string_field(item, "classification")?,
        published_classification
    );
    expect_eq!(field(item, "pricing")?, &Value::Null);
    expect_eq!(
        string_field(item, "unpriced_reason")?,
        "no_proven_billable_quantity"
    );

    let expected_reference =
        dynamodb_evidence_reference(case.check, resource, evidence, case.period, OBSERVED_AT_MS);
    let reference = field(item, "evidence_reference")?
        .as_array()
        .ok_or_else(|| "published evidence reference is not an array".to_owned())?;
    expect_eq!(reference.len(), expected_reference.as_bytes().len());
    for (actual, expected) in reference.iter().zip(expected_reference.as_bytes()) {
        expect_eq!(actual.as_u64(), Some(u64::from(*expected)));
    }

    let published_evidence = field(item, "evidence")?;
    let evidence_kind = match evidence.resource_kind {
        ResourceKind::GlobalTable => "global_table",
        ResourceKind::Stream => "stream",
    };
    expect_eq!(
        string_field(published_evidence, "resource_kind")?,
        evidence_kind
    );
    expect_eq!(
        field(published_evidence, "dependency_scope_complete")?.as_bool(),
        Some(evidence.dependency_scope_complete)
    );
    expect_eq!(
        field(published_evidence, "stream_enabled")?.as_bool(),
        evidence.stream_enabled
    );
    assert_json_number(
        published_evidence,
        "observed_interval_ms",
        evidence.observed_interval_ms,
    )?;
    assert_json_number(published_evidence, "replica_count", evidence.replica_count)?;
    assert_json_number(
        published_evidence,
        "replication_latency_ms",
        evidence.replication_latency_ms,
    )?;
    assert_json_number(
        published_evidence,
        "active_consumer_count",
        evidence.active_consumer_count,
    )?;
    assert_json_number(
        published_evidence,
        "iterator_age_ms",
        evidence.iterator_age_ms,
    )?;
    Ok(report)
}

fn assert_empty_report(encoded: &str) -> TestResult<Value> {
    let report = parse_report(encoded)?;
    expect!(field(&report, "assessment")?.is_object());
    expect!(published_items(&report)?.is_empty());
    Ok(report)
}

fn assert_rejected(
    view: &AssessmentView<'_>,
    case: &Case,
    resource: &ResourceKey,
    evidence: DynamoDbEvidence,
    policy: Policy,
) -> TestResult<Value> {
    let adverse = observation(case, resource, evidence);
    let adverse_batch = std::slice::from_ref(&adverse);
    expect!(
        recommendations_for_view(view, adverse_batch, policy)
            .map_err(|error| context_error("rejected recommendations", error))?
            .is_empty()
    );
    let rejected = encode_dynamodb_report(view, adverse_batch, policy)
        .map_err(|error| context_error("rejected report", error))?;
    assert_empty_report(&rejected)?;

    let valid = observation(case, resource, case.valid);
    let mut adverse_with_valid_reference = adverse.clone();
    adverse_with_valid_reference.evidence_reference = valid.evidence_reference;
    let mixed = [valid.clone(), adverse_with_valid_reference.clone()];
    expect!(
        recommendations_for_view(view, &mixed, policy)
            .map_err(|error| context_error("mixed recommendations", error))?
            .is_empty()
    );
    let mixed_report = encode_dynamodb_report(view, &mixed, policy)
        .map_err(|error| context_error("mixed report", error))?;
    assert_empty_report(&mixed_report)?;
    let adverse_first = [adverse_with_valid_reference, valid.clone()];
    expect!(
        recommendations_for_view(view, &adverse_first, policy)
            .map_err(|error| context_error("adverse-first recommendations", error))?
            .is_empty()
    );
    let adverse_first_report = encode_dynamodb_report(view, &adverse_first, policy)
        .map_err(|error| context_error("adverse-first report", error))?;
    assert_empty_report(&adverse_first_report)?;

    let recovered = [valid];
    let recovered_recommendations = recommendations_for_view(view, &recovered, policy)
        .map_err(|error| context_error("recovered recommendations", error))?;
    expect_eq!(recovered_recommendations.len(), 1);
    let recovered_report = encode_dynamodb_report(view, &recovered, policy)
        .map_err(|error| context_error("recovered report", error))?;
    let recovered_json = parse_report(&recovered_report)?;
    expect_eq!(published_items(&recovered_json)?.len(), 1);
    Ok(recovered_json)
}

fn assert_unbound(
    view: &AssessmentView<'_>,
    observation: DynamoDbObservation,
    policy: Policy,
) -> TestResult<()> {
    let observations = [observation];
    expect!(
        recommendations_for_view(view, &observations, policy)
            .map_err(|error| context_error("unbound recommendations", error))?
            .is_empty()
    );
    let report = encode_dynamodb_report(view, &observations, policy)
        .map_err(|error| context_error("unbound report", error))?;
    assert_empty_report(&report)?;
    Ok(())
}

#[test]
fn public_consumers_cover_deployed_ids_fail_closed_and_recover() -> TestResult<()> {
    let policy = Policy::standard();
    let cases = cases(policy);
    let findings = cases.iter().map(finding).collect::<TestResult<Vec<_>>>()?;
    let resources = cases.iter().map(resource).collect::<TestResult<Vec<_>>>()?;
    let assessment_view = view(&findings, &resources)?;
    let valid_observations = cases
        .iter()
        .zip(resources.iter())
        .map(|(case, resource)| observation(case, resource, case.valid))
        .collect::<Vec<_>>();

    let combined = recommendations_for_view(&assessment_view, &valid_observations, policy)
        .map_err(|error| context_error("combined recommendations", error))?;
    expect_eq!(combined.len(), cases.len());
    let combined_report = parse_report(
        &encode_dynamodb_report(&assessment_view, &valid_observations, policy)
            .map_err(|error| context_error("combined report", error))?,
    )?;
    expect_eq!(published_items(&combined_report)?.len(), cases.len());

    for (case, resource) in cases.iter().zip(resources.iter()) {
        let accepted_report = assert_accepted(&assessment_view, case, resource, case.valid, policy)
            .map_err(|error| format!("{}: {error}", case.check.as_str()))?;
        let repeated_report = assert_accepted(&assessment_view, case, resource, case.valid, policy)
            .map_err(|error| format!("{}: {error}", case.check.as_str()))?;
        expect_eq!(repeated_report, accepted_report);

        let below_report = assert_rejected(&assessment_view, case, resource, case.below, policy)?;
        expect_eq!(below_report, accepted_report);
        let above_findings = [finding_with_evidence(case, case.above)?];
        let above_resources = [resource.clone()];
        let above_view = view(&above_findings, &above_resources)?;
        assert_accepted(&above_view, case, resource, case.above, policy)?;

        for adverse in [
            case.missing_signal,
            case.missing_interval,
            case.incomplete_scope,
            case.counterexample,
        ] {
            let recovered = assert_rejected(&assessment_view, case, resource, adverse, policy)?;
            expect_eq!(recovered, accepted_report);
        }
        let mut forged = observation(case, resource, case.valid);
        match case.check {
            CheckId::StaleGlobalReplica => {
                forged.evidence.replication_latency_ms = Some(
                    case.valid
                        .replication_latency_ms
                        .unwrap_or_default()
                        .saturating_add(1),
                );
            }
            CheckId::UnconsumedStreamRetention => {
                forged.evidence.iterator_age_ms = Some(
                    case.valid
                        .iterator_age_ms
                        .unwrap_or_default()
                        .saturating_add(1),
                );
            }
        }
        assert_unbound(&assessment_view, forged, policy)?;
        for adverse in [
            case.missing_signal,
            case.missing_interval,
            case.incomplete_scope,
            case.counterexample,
        ] {
            let valid = observation(case, resource, case.valid);
            let mut adverse_first = observation(case, resource, adverse);
            adverse_first.evidence_reference = valid.evidence_reference;
            let adverse_first_batch = [adverse_first, valid];
            expect!(
                recommendations_for_view(&assessment_view, &adverse_first_batch, policy)
                    .map_err(|error| context_error("adverse-first recommendations", error))?
                    .is_empty()
            );
            let adverse_first_report =
                encode_dynamodb_report(&assessment_view, &adverse_first_batch, policy)
                    .map_err(|error| context_error("adverse-first report", error))?;
            assert_empty_report(&adverse_first_report)?;
        }

        let mut stale_timestamp = observation(case, resource, case.valid);
        stale_timestamp.observed_at_ms = stale_timestamp.observed_at_ms.saturating_sub(1);
        let mut missing_timestamp = observation(case, resource, case.valid);
        missing_timestamp.observed_at_ms = 0;
        let mut stale_reference = observation(case, resource, case.valid);
        stale_reference.evidence_reference =
            EvidenceReference::from_bytes([case.evidence_byte.wrapping_add(1); 32]);
        let mut stale_period = observation(case, resource, case.valid);
        stale_period.period = case.period.saturating_add(1);
        let mut wrong_check = observation(case, resource, case.valid);
        wrong_check.check = match case.check {
            CheckId::StaleGlobalReplica => CheckId::UnconsumedStreamRetention,
            CheckId::UnconsumedStreamRetention => CheckId::StaleGlobalReplica,
        };
        for unbound in [
            stale_timestamp,
            missing_timestamp,
            stale_reference,
            stale_period,
            wrong_check,
        ] {
            assert_unbound(&assessment_view, unbound, policy)?;
        }
        let recovered = assert_accepted(&assessment_view, case, resource, case.valid, policy)?;
        expect_eq!(recovered, accepted_report);
    }

    let duplicated = valid_observations
        .iter()
        .flat_map(|observation| [observation.clone(), observation.clone()])
        .collect::<Vec<_>>();
    let duplicate_recommendations = recommendations_for_view(&assessment_view, &duplicated, policy)
        .map_err(|error| context_error("duplicate recommendations", error))?;
    expect_eq!(duplicate_recommendations, combined);
    let duplicate_report = parse_report(
        &encode_dynamodb_report(&assessment_view, &duplicated, policy)
            .map_err(|error| context_error("duplicate report", error))?,
    )?;
    expect_eq!(
        published_items(&duplicate_report)?,
        published_items(&combined_report)?
    );
    for case in &cases {
        let matching = published_items(&duplicate_report)?
            .iter()
            .filter(|item| {
                item.get("check_id").and_then(Value::as_str) == Some(case.check.as_str())
                    && item.get("resource_id").and_then(Value::as_str) == Some(case.subject)
            })
            .count();
        expect_eq!(matching, 1);
    }
    Ok(())
}
