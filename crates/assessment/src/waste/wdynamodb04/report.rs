use serde_json::{Map, Value};

use super::{
    DynamoDbObservation, HygieneBatchError, HygieneRecommendation, Policy, recommendations_for_view,
};
use crate::evidence::view::AssessmentView;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DynamoDbReportError {
    #[error("DynamoDB observation batch was rejected: {0:?}")]
    Batch(HygieneBatchError),
    #[error("base assessment report failed: {0}")]
    Assessment(#[from] crate::report::json::JsonError),
    #[error("DynamoDB report serialization failed: {0}")]
    Serialization(String),
    #[error("DynamoDB report exceeds the assessment JSON byte limit")]
    OutputLimit,
}

/// Build and encode the complete assessment report with current DynamoDB
/// hygiene findings. The caller supplies typed observations from its AWS
/// adapter; each observation must match the current section timestamp and
/// finding's provenance reference, which commits to the complete typed payload,
/// period, source, subject and observation time. Hygiene output always carries
/// an explicit unpriced reason.
/// This public pure boundary deliberately does not construct observations from
/// inventory or invent missing service signals or price data.
pub fn encode_dynamodb_report(
    view: &AssessmentView<'_>,
    observations: &[DynamoDbObservation],
    policy: Policy,
) -> Result<String, DynamoDbReportError> {
    let recommendations =
        recommendations_for_view(view, observations, policy).map_err(DynamoDbReportError::Batch)?;
    let assessment = crate::report::json::encode(view)?;
    let assessment: Value = serde_json::from_str(&assessment)
        .map_err(|error| DynamoDbReportError::Serialization(error.to_string()))?;
    let items = recommendations
        .iter()
        .map(recommendation_json)
        .collect::<Vec<_>>();
    let mut report = Map::new();
    report.insert("assessment".to_owned(), assessment);
    report.insert("dynamodb_hygiene".to_owned(), Value::Array(items));
    let encoded = serde_json::to_string(&Value::Object(report))
        .map_err(|error| DynamoDbReportError::Serialization(error.to_string()))?;
    if encoded.len() > crate::report::json::MAX_ASSESSMENT_JSON_BYTES {
        return Err(DynamoDbReportError::OutputLimit);
    }
    Ok(encoded)
}

fn recommendation_json(recommendation: &HygieneRecommendation<'_>) -> Value {
    let finding = recommendation.finding.finding();
    let provenance = finding.selected_provenance();
    let evidence = recommendation.evidence;
    serde_json::json!({
        "check_id": recommendation.check.as_str(),
        "resource_kind": recommendation.finding.resource().kind.as_str(),
        "resource_id": recommendation.finding.resource().id.as_str(),
        "stable_finding_id": recommendation.finding.stable_id().as_bytes(),
        "evidence_source": finding.evidence_source(),
        "evidence_reference": provenance.evidence_reference().as_bytes(),
        "period": finding.period(),
        "classification": match recommendation.classification {
            super::Classification::ReviewReplica => "review_replica",
            super::Classification::ReviewStream => "review_stream",
            _ => "not_eligible",
        },
        "evidence": {
            "resource_kind": match evidence.resource_kind {
                super::ResourceKind::GlobalTable => "global_table",
                super::ResourceKind::Stream => "stream",
            },
            "observed_interval_ms": evidence.observed_interval_ms,
            "dependency_scope_complete": evidence.dependency_scope_complete,
            "replica_count": evidence.replica_count,
            "replication_latency_ms": evidence.replication_latency_ms,
            "stream_enabled": evidence.stream_enabled,
            "active_consumer_count": evidence.active_consumer_count,
            "iterator_age_ms": evidence.iterator_age_ms,
        },
        "pricing": null,
        "unpriced_reason": "no_proven_billable_quantity",
    })
}
