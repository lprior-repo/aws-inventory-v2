mod decision;
mod provider;
mod sql;
#[cfg(inventory_verus)]
#[path = "../../../../specs/verus/proofaiq11.rs"]
mod proofaiq11;

use super::{q03, q10};
use decision::{authorize, Authorization};
pub use provider::{
    ProviderAdapter, ProviderConsent, ProviderError, ProviderFact, ProviderField, ProviderFuture,
    ProviderOutcome, ProviderRequest, MAX_PROVIDER_FACT_BYTES, MAX_PROVIDER_FIELDS,
    MAX_PROVIDER_IDENTIFIERS, MAX_PROVIDER_VALUE_BYTES,
};
use provider::run_provider;
use q03::{
    AstLimits, BindError, CompiledReadPlan, QueryBudget, QueryOutcome, QueryProvenance,
    ReadPlanTemplate, Scalar, SnapshotArchive, SnapshotTables,
};
use q10::{BillingConstraint, DisplayOutcome, QuestionContext, SourceCatalog, VisiblePlan};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

pub const QUERY_VERSION: u16 = 1;
pub const MAX_QUESTION_BYTES: usize = 4_096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinnedRevision {
    revision_id: String,
    revision_time_ms: i64,
    catalog_digest: [u8; 32],
    as_of_ms: i64,
}

impl PinnedRevision {
    pub fn revision_id(&self) -> &str { &self.revision_id }
    pub const fn revision_time_ms(&self) -> i64 { self.revision_time_ms }
    pub const fn catalog_digest(&self) -> &[u8; 32] { &self.catalog_digest }
    pub const fn as_of_ms(&self) -> i64 { self.as_of_ms }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewOutcome<'a> {
    Ready(Box<QueryPreview<'a>>),
    Clarify(q10::Clarification),
    Unsupported(UnsupportedReason),
    Unavailable(q03::AsOfError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsupportedReason {
    Intent(q10::UnsupportedReason),
    BillingUnavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryPreview<'a> {
    plan: VisiblePlan,
    display: String,
    sql: String,
    compiled: CompiledReadPlan,
    snapshot: &'a SnapshotTables,
    pinned: PinnedRevision,
    plan_hash: [u8; 32],
    provider_fields: Vec<ProviderField>,
}

impl QueryPreview<'_> {
    pub fn plan(&self) -> &VisiblePlan { &self.plan }
    pub fn display(&self) -> &str { &self.display }
    pub fn exact_sql(&self) -> &str { &self.sql }
    pub fn typed_binds(&self) -> &[Scalar] { self.compiled.parameters() }
    pub fn compiled_plan(&self) -> &CompiledReadPlan { &self.compiled }
    pub fn pinned_revision(&self) -> &PinnedRevision { &self.pinned }
    pub const fn plan_hash(&self) -> &[u8; 32] { &self.plan_hash }
    pub fn provider_fields(&self) -> &[ProviderField] { &self.provider_fields }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approval {
    plan_hash: [u8; 32],
    query_version: u16,
    pinned: PinnedRevision,
    provider_fields: Vec<ProviderField>,
    snapshot_identity: Arc<u8>,
}

impl Approval {
    pub const fn query_version(&self) -> u16 { self.query_version }
    pub const fn plan_hash(&self) -> &[u8; 32] { &self.plan_hash }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewDecision {
    Approved(Approval),
    Declined,
}

pub fn approve_preview(preview: &QueryPreview<'_>) -> ReviewDecision {
    ReviewDecision::Approved(Approval {
        plan_hash: preview.plan_hash,
        query_version: QUERY_VERSION,
        pinned: preview.pinned.clone(),
        provider_fields: preview.provider_fields.clone(),
        snapshot_identity: Arc::clone(preview.snapshot.identity_token()),
    })
}

pub fn decline_preview() -> ReviewDecision { ReviewDecision::Declined }

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PreviewError {
    #[error("provider request contains duplicate or unsupported fields")]
    ProviderFields,
    #[error("question is empty, malformed, or exceeds its byte limit")]
    QuestionLimit,
    #[error("query preview allocation failed")]
    Allocation,
    #[error("read-only query compilation rejected the reviewed plan")]
    QueryRejected,
    #[error("read-only query binding did not match the reviewed plan")]
    BindRejected,
    #[error("plan hash input is outside its byte bound")]
    HashInputLimit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ExecutionReject {
    #[error("plan review was declined")]
    ApprovalDeclined,
    #[error("approval does not match the exact preview plan")]
    ApprovalDoesNotMatchPlan,
    #[error("approved revision is not the pinned local snapshot")]
    RevisionDoesNotMatchPlan,
    #[error("provider consent does not match the approved fields and plan")]
    ProviderConsentDoesNotMatchPlan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorizedExecution {
    authorization: Authorization,
    plan_hash: [u8; 32],
    pinned: PinnedRevision,
    provider_fields: Vec<ProviderField>,
    provider_authorized: bool,
    provider_requested: bool,
}

impl AuthorizedExecution {
    pub const fn plan_hash(&self) -> &[u8; 32] { &self.plan_hash }
    pub fn pinned_revision(&self) -> &PinnedRevision { &self.pinned }
}

pub fn preview_question<'a>(
    question: &str,
    context: &QuestionContext,
    sources: &SourceCatalog,
    archive: &'a SnapshotArchive,
    as_of_ms: i64,
    provider_fields: &[ProviderField],
) -> Result<PreviewOutcome<'a>, PreviewError> {
    if question.is_empty() || question.len() > MAX_QUESTION_BYTES
        || question.chars().any(char::is_control) {
        return Err(PreviewError::QuestionLimit);
    }

    match q10::respond_to_question(question, context, sources).map_err(|_| PreviewError::QueryRejected)? {
        DisplayOutcome::Clarify(reason) => Ok(PreviewOutcome::Clarify(reason)),
        DisplayOutcome::Unsupported(reason) => Ok(PreviewOutcome::Unsupported(UnsupportedReason::Intent(reason))),
        DisplayOutcome::Ready { plan, display } => {
            validate_provider_fields(provider_fields)?;
            let snapshot = match archive.select_as_of(as_of_ms) {
                Ok(snapshot) => snapshot,
                Err(error) => return Ok(PreviewOutcome::Unavailable(error)),
            };
            let pinned = pin(snapshot.provenance(), as_of_ms)?;
            if matches!(plan.billing(), BillingConstraint::Unknown(_)) {
                return Ok(PreviewOutcome::Unsupported(UnsupportedReason::BillingUnavailable));
            }
            let request = sql::for_visible_plan(&plan)?;
            let compiled = compile_request(&request.sql, &request.parameters, snapshot)?;
            let plan_hash = hash_preview(&request.sql, compiled.parameters(), &pinned, provider_fields)?;
            Ok(PreviewOutcome::Ready(Box::new(QueryPreview {
                plan: *plan,
                display,
                sql: request.sql,
                compiled,
                snapshot,
                pinned,
                plan_hash,
                provider_fields: provider_fields.to_vec(),
            })))
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn authorize_reviewed_plan(
    preview: &QueryPreview<'_>,
    decision: ReviewDecision,
    provider_consent: Option<&ProviderConsent>,
) -> Result<AuthorizedExecution, ExecutionReject> {
    let approval = match decision {
        ReviewDecision::Approved(approval) => Some(approval),
        ReviewDecision::Declined => None,
    };
    let Some(approval) = approval else {
        let declined = matches!(authorize(false, false, false, false, false), Authorization::Reject);
        return if declined { Err(ExecutionReject::ApprovalDeclined) }
            else { Err(ExecutionReject::ApprovalDoesNotMatchPlan) };
    };
    let plan_matches = approval.query_version == QUERY_VERSION && approval.plan_hash == preview.plan_hash
        && approval.provider_fields == preview.provider_fields;
    let revision_matches = same_revision(&approval.pinned, &preview.pinned)
        && Arc::ptr_eq(&approval.snapshot_identity, preview.snapshot.identity_token())
        && provenance_matches(preview.snapshot.provenance(), &preview.pinned);
    let provider_requested = !preview.provider_fields.is_empty();
    let consent_matches = provider_consent.is_some_and(|consent| {
        consent.matches(&preview.plan_hash, &preview.pinned, &preview.provider_fields)
    });
    if provider_consent.is_some() && !consent_matches {
        return Err(ExecutionReject::ProviderConsentDoesNotMatchPlan);
    }
    let authorization = authorize(true, plan_matches, revision_matches, provider_requested, consent_matches);
    match authorization {
        Authorization::Reject if !plan_matches => Err(ExecutionReject::ApprovalDoesNotMatchPlan),
        Authorization::Reject if !revision_matches => Err(ExecutionReject::RevisionDoesNotMatchPlan),
        Authorization::Reject if provider_requested && !consent_matches => Err(ExecutionReject::ProviderConsentDoesNotMatchPlan),
        Authorization::Reject => Err(ExecutionReject::ApprovalDoesNotMatchPlan),
        Authorization::LocalOnly => Ok(AuthorizedExecution {
            authorization,
            plan_hash: preview.plan_hash,
            pinned: preview.pinned.clone(),
            provider_fields: Vec::new(),
            provider_authorized: false,
            provider_requested,
        }),
        Authorization::LocalAndProvider => Ok(AuthorizedExecution {
            authorization,
            plan_hash: preview.plan_hash,
            pinned: preview.pinned.clone(),
            provider_fields: preview.provider_fields.clone(),
            provider_authorized: true,
            provider_requested,
        }),
    }
}

pub struct QueryRun<'a> {
    pub query: QueryOutcome,
    pub cited_ids: Option<Vec<String>>,
    pub provider: ProviderOutcome,
    pub plan_hash: [u8; 32],
    pub pinned_revision: PinnedRevision,
    pub exact_sql: &'a str,
    pub typed_binds: &'a [Scalar],
}

pub async fn run_approved_query<'a>(
    preview: &'a QueryPreview<'_>,
    decision: ReviewDecision,
    provider_consent: Option<&ProviderConsent>,
    provider: Option<&mut dyn ProviderAdapter>,
    budget: QueryBudget,
    cancel: &CancellationToken,
) -> Result<QueryRun<'a>, ExecutionReject> {
    let execution = authorize_reviewed_plan(preview, decision, provider_consent)?;
    if cancel.is_cancelled() {
        return Ok(cancelled_result(preview, execution));
    }
    let outcome = q03::execute_snapshot(preview.snapshot, &preview.compiled, budget, cancel).await;
    if cancel.is_cancelled() {
        return Ok(cancelled_result(preview, execution));
    }
    let cited_ids = authorized_citations(&outcome, &execution);
    let mut provider_result = if execution.provider_authorized && cited_ids.is_some() {
        run_provider(
            cited_ids.as_deref(),
            &execution.provider_fields,
            provider_consent,
            &execution.plan_hash,
            &execution.pinned,
            provider,
            cancel,
        ).await
    } else if execution.provider_authorized {
        ProviderOutcome::SkippedIncompleteLocalQuery
    } else if execution.provider_requested {
        ProviderOutcome::ConsentWithheld
    } else {
        ProviderOutcome::NotRequested
    };
    let (outcome, cited_ids) = if cancel.is_cancelled() {
        provider_result = if execution.provider_authorized { ProviderOutcome::Cancelled } else { provider_result };
        (QueryOutcome::Cancelled, None)
    } else {
        (outcome, cited_ids)
    };
    Ok(QueryRun {
        query: outcome,
        cited_ids,
        provider: provider_result,
        plan_hash: execution.plan_hash,
        pinned_revision: execution.pinned,
        exact_sql: &preview.sql,
        typed_binds: preview.compiled.parameters(),
    })
}

fn authorized_citations(outcome: &QueryOutcome, execution: &AuthorizedExecution) -> Option<Vec<String>> {
    let locally_complete = matches!(outcome, QueryOutcome::Complete { .. });
    let revision_matches = matches!(outcome,
        QueryOutcome::Complete { provenance, .. }
            if provenance_matches(provenance, &execution.pinned)
    );
    if decision::may_publish_citations(execution.authorization.code(), locally_complete, revision_matches) {
        complete_ids(outcome, &execution.pinned)
    } else {
        None
    }
}

fn cancelled_result<'a>(preview: &'a QueryPreview<'_>, execution: AuthorizedExecution) -> QueryRun<'a> {
    QueryRun {
        query: QueryOutcome::Cancelled,
        cited_ids: None,
        provider: if execution.provider_authorized { ProviderOutcome::Cancelled }
            else if execution.provider_requested { ProviderOutcome::ConsentWithheld }
            else { ProviderOutcome::NotRequested },
        plan_hash: execution.plan_hash,
        pinned_revision: execution.pinned,
        exact_sql: &preview.sql,
        typed_binds: preview.compiled.parameters(),
    }
}

fn compile_request(
    sql: &str,
    values: &[Scalar],
    snapshot: &SnapshotTables,
) -> Result<CompiledReadPlan, PreviewError> {
    let ast = q03::parse_read_ast(sql, AstLimits::default()).map_err(|_| PreviewError::QueryRejected)?;
    let template: ReadPlanTemplate = q03::compile_read_plan_template(ast, snapshot.schema())
        .map_err(|_| PreviewError::QueryRejected)?;
    template.bind(values).map_err(map_bind_error)
}

fn map_bind_error(_: BindError) -> PreviewError { PreviewError::BindRejected }

fn validate_provider_fields(fields: &[ProviderField]) -> Result<(), PreviewError> {
    if fields.len() > provider::MAX_PROVIDER_FIELDS
        || fields.iter().enumerate().any(|(index, field)| fields.get(..index).is_some_and(|prior| prior.contains(field))) {
        return Err(PreviewError::ProviderFields);
    }
    Ok(())
}

fn pin(provenance: &QueryProvenance, as_of_ms: i64) -> Result<PinnedRevision, PreviewError> {
    let mut revision_id = String::new();
    revision_id.try_reserve_exact(provenance.revision_id.len()).map_err(|_| PreviewError::Allocation)?;
    revision_id.push_str(&provenance.revision_id);
    Ok(PinnedRevision {
        revision_id,
        revision_time_ms: provenance.revision_time_ms,
        catalog_digest: provenance.catalog_digest,
        as_of_ms,
    })
}

fn same_revision(left: &PinnedRevision, right: &PinnedRevision) -> bool {
    left.revision_id == right.revision_id && left.revision_time_ms == right.revision_time_ms
        && left.catalog_digest == right.catalog_digest && left.as_of_ms == right.as_of_ms
}

fn provenance_matches(provenance: &QueryProvenance, pinned: &PinnedRevision) -> bool {
    provenance.revision_id == pinned.revision_id
        && provenance.revision_time_ms == pinned.revision_time_ms
        && provenance.catalog_digest == pinned.catalog_digest
}


fn hash_preview(
    sql: &str,
    parameters: &[Scalar],
    pinned: &PinnedRevision,
    provider_fields: &[ProviderField],
) -> Result<[u8; 32], PreviewError> {
    let mut hash = Sha256::new();
    hash.update(b"aws-inventory-v2:aiq11:reviewed-query:v1");
    hash.update(QUERY_VERSION.to_le_bytes());
    hash_piece(&mut hash, sql.as_bytes())?;
    hash_piece(&mut hash, pinned.revision_id.as_bytes())?;
    hash.update(pinned.revision_time_ms.to_le_bytes());
    hash.update(pinned.catalog_digest);
    hash.update(pinned.as_of_ms.to_le_bytes());
    let parameter_count = u64::try_from(parameters.len()).map_err(|_| PreviewError::HashInputLimit)?;
    hash.update(parameter_count.to_le_bytes());
    for value in parameters { hash_scalar(&mut hash, value)?; }
    let provider_field_count = u64::try_from(provider_fields.len()).map_err(|_| PreviewError::HashInputLimit)?;
    hash.update(provider_field_count.to_le_bytes());
    for field in provider_fields { hash.update([field.code()]); }
    Ok(hash.finalize().into())
}

fn hash_piece(hash: &mut Sha256, bytes: &[u8]) -> Result<(), PreviewError> {
    let length = u64::try_from(bytes.len()).map_err(|_| PreviewError::HashInputLimit)?;
    hash.update(length.to_le_bytes());
    hash.update(bytes);
    Ok(())
}

fn hash_scalar(hash: &mut Sha256, scalar: &Scalar) -> Result<(), PreviewError> {
    match scalar {
        Scalar::Null => { hash.update([0]); }
        Scalar::Boolean(value) => { hash.update([1, u8::from(*value)]); }
        Scalar::Integer(value) => { hash.update([2]); hash.update(value.to_le_bytes()); }
        Scalar::Text(value) => { hash.update([3]); hash_piece(hash, value.as_bytes())?; }
        Scalar::TimestampMillis(value) => { hash.update([4]); hash.update(value.to_le_bytes()); }
    }
    Ok(())
}

fn complete_ids(outcome: &QueryOutcome, pinned: &PinnedRevision) -> Option<Vec<String>> {
    let QueryOutcome::Complete { rows, provenance, .. } = outcome else { return None; };
    if rows.len() > q03::MAX_OUTPUT_ROWS { return None; }
    let mut ids = Vec::new();
    let mut seen = std::collections::HashSet::new();
    if ids.try_reserve_exact(rows.len()).is_err() || seen.try_reserve(rows.len()).is_err() { return None; }
    for row in rows {
        let Some(Scalar::Text(identifier)) = row.0.first() else { return None; };
        if identifier.is_empty() || identifier.len() > 256 || identifier.chars().any(char::is_control) {
            return None;
        }
        if !seen.insert(identifier.as_ref()) { return None; }
        let mut value = String::new();
        if value.try_reserve_exact(identifier.len()).is_err() { return None; }
        value.push_str(identifier);
        ids.push(value);
    }
    if !provenance_matches(provenance, pinned) { return None; }
    Some(ids)
}

#[cfg(test)]
mod tests {
    use super::{decision::{authorization_from_code, authorize, may_publish_citations, Authorization}, q03, Arc, PinnedRevision};

    #[test]
    fn approval_and_provider_consent_are_independent_authorities() {
        let rejected = authorize(false, true, true, false, false);
        let local = authorize(true, true, true, false, false);
        let local_with_request_without_consent = authorize(true, true, true, true, false);
        let provider = authorize(true, true, true, true, true);
        assert_eq!(rejected, Authorization::Reject);
        assert_eq!(local, Authorization::LocalOnly);
        assert_eq!(local_with_request_without_consent, Authorization::LocalOnly);
        assert_eq!(provider, Authorization::LocalAndProvider);
        assert_eq!(rejected.code(), 0);
        assert_eq!(local.code(), 1);
        assert_eq!(provider.code(), 2);
    }

    #[test]
    fn citation_gate_uses_only_complete_revision_matched_authorized_codes() {
        for code in 0..=u8::MAX {
            let allowed = code == 1 || code == 2;
            assert_eq!(may_publish_citations(code, true, true), allowed);
            assert!(!may_publish_citations(code, false, true));
            assert!(!may_publish_citations(code, true, false));
        }
    }

    #[test]
    fn scalar_authorization_codes_map_exhaustively_to_public_outcomes() {
        for code in 0..=u8::MAX {
            let expected = match code {
                0 => Authorization::Reject,
                1 => Authorization::LocalOnly,
                2 => Authorization::LocalAndProvider,
                _ => Authorization::Reject,
            };
            assert_eq!(authorization_from_code(code), expected);
        }
    }

    #[test]
    fn citation_ids_reject_duplicates_and_preserve_distinct_ids() {
        let revision_id = String::from("revision-q11");
        let pinned = PinnedRevision {
            revision_id: revision_id.clone(),
            revision_time_ms: 12,
            catalog_digest: [7; 32],
            as_of_ms: 15,
        };
        let provenance = q03::QueryProvenance {
            revision_id,
            revision_time_ms: 12,
            catalog_digest: [7; 32],
        };
        let rows = vec![
            q03::EvalRow(vec![q03::Scalar::Text(Arc::from("resource-a"))]),
            q03::EvalRow(vec![q03::Scalar::Text(Arc::from("resource-b"))]),
        ];
        let outcome = q03::QueryOutcome::Complete {
            columns: Vec::new(),
            rows,
            provenance,
        };
        assert_eq!(super::complete_ids(&outcome, &pinned), Some(vec![String::from("resource-a"), String::from("resource-b")]));
        let duplicate = q03::QueryOutcome::Complete {
            columns: Vec::new(),
            rows: vec![
                q03::EvalRow(vec![q03::Scalar::Text(Arc::from("resource-a"))]),
                q03::EvalRow(vec![q03::Scalar::Text(Arc::from("resource-a"))]),
            ],
            provenance: q03::QueryProvenance::new("revision-q11", 12, [7; 32]),
        };
        assert_eq!(super::complete_ids(&duplicate, &pinned), None);
        let mismatched = q03::QueryOutcome::Complete {
            columns: Vec::new(),
            rows: Vec::new(),
            provenance: q03::QueryProvenance::new("other-revision", 12, [7; 32]),
        };
        assert_eq!(super::complete_ids(&mismatched, &pinned), None);
    }
}
