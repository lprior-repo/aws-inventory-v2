use crate::palette::{contains_search, search_key};
use inventory_assessment::query::library::capture_decision::Reason;
use inventory_assessment::query::library::{LibraryRunError, QuestionDocumentation};
use inventory_assessment::query::library::{Question, Subject};
use inventory_assessment::query::q03::{ColumnSchema, EvalRow, QueryOutcome, Scalar};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum State {
    Answered,
    NotAssessed,
    Failed,
}

impl State {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Answered => "Answered",
            Self::NotAssessed => "Not assessed",
            Self::Failed => "Failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Answer {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub provenance: String,
}

impl Answer {
    pub(crate) fn row_count(&self) -> usize {
        self.rows.len()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub subject: Subject,
    pub question: Question,
    pub id: String,
    pub name: String,
    pub title: String,
    pub subject_label: String,
    pub state: State,
    pub answer: Option<Answer>,
    pub missing: String,
    pub documentation: QuestionDocumentation,
    pub generation: u64,
}

impl Entry {
    pub(crate) fn answered_answer(&self) -> Option<&Answer> {
        if self.state == State::Answered {
            self.answer.as_ref()
        } else {
            None
        }
    }

    pub(crate) fn fail(&mut self, error: String) {
        self.state = State::Failed;
        self.answer = None;
        self.missing = error;
    }
    pub(crate) fn detail(&self) -> String {
        let mut text = String::new();
        text.push_str(&format!("{}\n{}\n", self.id, self.title));
        text.push_str(&format!("Subject: {}\n", self.subject_label));
        text.push_str(&format!(
            "Eligibility: {}\n",
            self.documentation.eligibility
        ));
        text.push_str(&format!(
            "Input units: {}\n",
            self.documentation.input_units
        ));
        if let Some(answer) = self.answered_answer() {
            text.push_str(&format!(
                "Answered: {} rows, {} columns\n",
                answer.row_count(),
                answer.columns.len()
            ));
            if answer.rows.is_empty() && !self.missing.is_empty() {
                text.push_str(&self.missing);
                text.push('\n');
            }
            push_rows(&mut text, answer);
        } else {
            text.push_str(&format!("{}: {}\n", self.state.label(), self.missing));
            if let Some(answer) = &self.answer {
                text.push_str(&format!(
                    "First {} rows only, more exist:\n",
                    answer.row_count()
                ));
                push_rows(&mut text, answer);
            }
        }
        text
    }
}

fn push_rows(text: &mut String, answer: &Answer) {
    text.push_str(&answer.columns.join(" | "));
    text.push('\n');
    for row in &answer.rows {
        text.push_str(&row.join(" | "));
        text.push('\n');
    }
    text.push_str(&answer.provenance);
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    pub total: usize,
    pub answered: usize,
    pub not_assessed: usize,
    pub failed: usize,
    pub rows: usize,
}

pub(crate) fn catalog() -> Vec<Entry> {
    let mut entries = Vec::with_capacity(Subject::ALL.len().saturating_mul(Question::ALL.len()));
    for subject in Subject::ALL {
        for question in Question::ALL {
            entries.push(unrun(subject, question));
        }
    }
    entries
}

fn missing_data_reason(subject: Subject, question: Question) -> String {
    format!(
        "Missing stored data: no complete capture of {} resources in this database, so {} cannot be answered yet. Run a full sweep for {} first.",
        subject.native_kind(),
        name_for(subject, question),
        subject.native_kind()
    )
}

pub(crate) fn is_answerable(entry: &Entry) -> bool {
    entry.state == State::Answered && entry.answer.is_some()
}

fn unrun(subject: Subject, question: Question) -> Entry {
    Entry {
        subject,
        question,
        id: id_for(subject, question),
        name: name_for(subject, question),
        title: title_for(subject, question),
        subject_label: subject.native_kind().to_owned(),
        state: State::NotAssessed,
        answer: None,
        missing: missing_data_reason(subject, question),
        documentation: question.documentation_for(subject),
        generation: 0,
    }
}

pub(crate) fn from_outcome(subject: Subject, question: Question, outcome: QueryOutcome) -> Entry {
    match outcome {
        QueryOutcome::Complete {
            columns,
            rows,
            provenance,
        } => answered(subject, question, columns, rows, provenance.revision_id),
        QueryOutcome::Truncated {
            columns,
            rows,
            reason,
            provenance,
        } => Entry {
            answer: Some(Answer {
                columns: column_names(&columns),
                rows: rows.into_iter().map(|row| row_cells(&row)).collect(),
                provenance: format!(
                    "truncated ({:?}) · revision {}",
                    reason, provenance.revision_id
                ),
            }),
            state: State::Failed,
            missing: format!("truncated: {:?}", reason),
            ..unrun(subject, question)
        },
        QueryOutcome::Cancelled => Entry {
            state: State::Failed,
            missing: "cancelled before completion".to_owned(),
            ..unrun(subject, question)
        },
        QueryOutcome::Rejected(reject) => Entry {
            state: State::Failed,
            missing: format!("rejected: {reject:?}"),
            ..unrun(subject, question)
        },
        QueryOutcome::Unavailable(error) => Entry {
            state: State::NotAssessed,
            missing: format!(
                "{} (no committed snapshot at or before the requested time: {error:?})",
                missing_data_reason(subject, question)
            ),
            ..unrun(subject, question)
        },
    }
}

fn answered(
    subject: Subject,
    question: Question,
    columns: Vec<ColumnSchema>,
    rows: Vec<EvalRow>,
    revision: String,
) -> Entry {
    if rows.is_empty() {
        return Entry {
            answer: Some(Answer {
                columns: column_names(&columns),
                rows: Vec::new(),
                provenance: format!("revision {revision}"),
            }),
            state: State::Answered,
            missing: format!(
                "None found: no {} matched this question in the complete capture.",
                subject.native_kind()
            ),
            ..unrun(subject, question)
        };
    }
    Entry {
        answer: Some(Answer {
            columns: column_names(&columns),
            rows: rows.into_iter().map(|row| row_cells(&row)).collect(),
            provenance: format!("revision {revision}"),
        }),
        state: State::Answered,
        missing: String::new(),
        ..unrun(subject, question)
    }
}

pub(crate) fn from_library_error(
    subject: Subject,
    question: Question,
    error: LibraryRunError,
) -> Entry {
    match error {
        LibraryRunError::CoverageIncomplete => Entry {
            state: State::NotAssessed,
            missing: "coverage incomplete: no complete scope for this subject".to_owned(),
            ..unrun(subject, question)
        },
        other => Entry {
            state: State::Failed,
            missing: format!("{other}"),
            ..unrun(subject, question)
        },
    }
}

pub(crate) const NO_CATALOG: &str =
    "Questions need the AWS service catalog, and this database has none.";
pub(crate) const UNREADABLE_CATALOG: &str =
    "Questions need the AWS service catalog, and this database's copy can't be read.";

pub(crate) fn from_reason(subject: Subject, question: Question, reason: Reason) -> Entry {
    match reason {
        Reason::NoCatalog => Entry {
            state: State::NotAssessed,
            missing: NO_CATALOG.to_owned(),
            ..unrun(subject, question)
        },
        Reason::UnreadableCatalog => Entry {
            state: State::NotAssessed,
            missing: UNREADABLE_CATALOG.to_owned(),
            ..unrun(subject, question)
        },
        Reason::CoverageIncomplete | Reason::NotSwept => Entry {
            state: State::NotAssessed,
            missing: format!("coverage incomplete ({})", reason.as_str()),
            ..unrun(subject, question)
        },
        _ => Entry {
            state: State::Failed,
            missing: format!("{reason}"),
            ..unrun(subject, question)
        },
    }
}

#[derive(Debug)]
pub(crate) struct LibraryError {
    pub entry: Box<Entry>,
}

impl LibraryError {
    pub(crate) fn new(subject: Subject, question: Question, reason: Reason) -> Self {
        Self {
            entry: Box::new(from_reason(subject, question, reason)),
        }
    }
}

#[derive(Debug)]
pub(crate) enum LibraryResult {
    Ok(Box<Entry>),
    Err(LibraryError),
}

fn column_names(columns: &[ColumnSchema]) -> Vec<String> {
    columns.iter().map(|column| column.name.clone()).collect()
}

fn row_cells(row: &EvalRow) -> Vec<String> {
    row.0.iter().map(scalar_text).collect()
}

fn scalar_text(scalar: &Scalar) -> String {
    match scalar {
        Scalar::Null => "NULL".to_owned(),
        Scalar::Boolean(value) => value.to_string(),
        Scalar::Integer(value) => value.to_string(),
        Scalar::Text(value) => value.to_string(),
        Scalar::TimestampMillis(value) => value.to_string(),
    }
}

fn id_for(subject: Subject, question: Question) -> String {
    format!("Q{}", question.id_value(subject))
}

fn name_for(subject: Subject, question: Question) -> String {
    format!(
        "ailib{:02}.{}",
        subject.pack_number(),
        question.documentation_for(subject).stable_name
    )
}

fn title_for(subject: Subject, question: Question) -> String {
    format!("{} {}", subject_plain(subject), question_plain(question))
}

fn subject_plain(subject: Subject) -> &'static str {
    match subject {
        Subject::Instances => "EC2 instances",
        Subject::Volumes => "EC2 volumes",
        Subject::Snapshots => "EC2 snapshots",
        Subject::Vpcs => "EC2 VPCs",
        Subject::Subnets => "EC2 subnets",
        Subject::Addresses => "EC2 Elastic IPs",
        Subject::NatGateways => "EC2 NAT gateways",
        Subject::LoadBalancers => "load balancers",
        Subject::Databases => "RDS instances",
        Subject::Clusters => "EKS clusters",
        Subject::Buckets => "S3 buckets",
        Subject::Functions => "Lambda functions",
        Subject::Queues => "SQS queues",
        Subject::Topics => "SNS topics",
        Subject::Containers => "ECS clusters",
        Subject::LogGroups => "CloudWatch Log Groups",
        Subject::Backups => "AWS Backup vaults",
        Subject::Certificates => "ACM certificates",
        Subject::Endpoints => "EC2 VPC endpoints",
        Subject::Stacks => "CloudFormation stacks",
    }
}

fn question_plain(question: Question) -> &'static str {
    match question {
        Question::Identifiers => "by identifier",
        Question::CountByAccount => "by account",
        Question::CountByRegion => "by region",
        Question::ByState => "by state",
        Question::MissingDetails => "with missing details",
    }
}

pub(crate) fn counts(entries: &[Entry]) -> Counts {
    let mut counts = Counts {
        total: entries.len(),
        ..Counts::default()
    };
    for entry in entries {
        match entry.state {
            State::Answered => counts.answered = counts.answered.saturating_add(1),
            State::NotAssessed => counts.not_assessed = counts.not_assessed.saturating_add(1),
            State::Failed => counts.failed = counts.failed.saturating_add(1),
        }
        if let Some(answer) = entry.answered_answer() {
            counts.rows = counts.rows.saturating_add(answer.row_count());
        }
    }
    counts
}

pub(crate) fn matching(entries: &[Entry], query: &str, state: Option<State>) -> Vec<usize> {
    let needle = search_key(query.trim());
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            state.is_none_or(|selected| entry.state == selected)
                && (contains_search(&entry.title, &needle)
                    || contains_search(&entry.subject_label, &needle)
                    || contains_search(&entry.id, &needle)
                    || contains_search(&entry.name, &needle)
                    || contains_search(&entry.missing, &needle))
        })
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_assessment::query::library::capture::{
        build_capture, captured_coverage, planned_roots,
    };
    use inventory_assessment::query::library::run::run_library;
    use inventory_core::catalog::runtime::RuntimeCatalog;
    use inventory_core::inventory::ScopeOutcome;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
    use inventory_core::record::{FieldId, KeyRef, Record, RecordBuilder, ValueRef};
    use inventory_read::native::NativeReadContract;
    use inventory_read::pg::StoredScopeOutcome;
    use tokio_util::sync::CancellationToken;

    fn catalog() -> RuntimeCatalog<'static> {
        RuntimeCatalog::from_bytes(include_bytes!("../../../../catalog/aws-api.catalog")).unwrap()
    }

    fn contract(catalog: &RuntimeCatalog<'_>) -> NativeReadContract {
        NativeReadContract {
            endpoint_host: "fixture".to_owned(),
            endpoint_port: 5432,
            catalog_digest: *catalog.source_digest(),
            database_name: "inventory".to_owned(),
            database_oid: 1,
            collation: "C".to_owned(),
            collation_version: None,
            collation_provider: "libc".to_owned(),
            locale: Some("C".to_owned()),
            actual_collation_version: None,
        }
    }

    fn record(text: &str) -> Record {
        let mut builder = RecordBuilder::new(
            text.len()
                .saturating_add(1_024)
                .min(inventory_core::record::MAX_RECORD_BYTES),
            8,
            4,
        )
        .unwrap();
        builder.begin_map(None).unwrap();
        builder
            .scalar(
                Some(KeyRef::Field(FieldId::new(13_214).unwrap())),
                ValueRef::Text(text),
            )
            .unwrap();
        builder.end().unwrap();
        builder.finish().unwrap()
    }

    #[tokio::test]
    async fn branched_root_missing_is_not_assessed_never_answered() {
        let catalog = catalog();
        let registration =
            inventory_assessment::query::library::subject_fields::subject_registration(
                &catalog,
                Subject::Instances,
            )
            .unwrap();
        let kind = Kind::parse(Subject::Instances.catalog_kind()).unwrap();
        let planned = planned_roots(&catalog, Subject::Instances).unwrap();
        let observed = captured_coverage(
            &planned
                .iter()
                .take(1)
                .map(|root| {
                    let account = AccountId::parse("111111111111").unwrap();
                    let region = Region::parse("us-east-1").unwrap();
                    let key = inventory_assessment::query::library::capture::planned_key(
                        &account, &region, root,
                    )
                    .unwrap();
                    StoredScopeOutcome {
                        scope_key: key.into_boxed_slice(),
                        account,
                        region,
                        service: root.service.clone(),
                        operation: root.operation.clone(),
                        has_parent: false,
                        outcome: ScopeOutcome::Complete,
                    }
                })
                .collect::<Vec<_>>(),
            &planned,
            &kind,
        );
        let capture = build_capture(
            contract(&catalog),
            &registration,
            &kind,
            observed,
            vec![(
                ResourceKey {
                    account: AccountId::parse("111111111111").unwrap(),
                    region: Region::parse("us-east-1").unwrap(),
                    kind: kind.clone(),
                    id: ResourceId::parse("i-1").unwrap(),
                },
                record("running"),
            )],
        )
        .unwrap();
        let answer = run_library(
            &capture,
            Subject::Instances,
            Question::Identifiers,
            None,
            None,
            inventory_assessment::query::q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
        assert!(answer.is_err());
        let entry = from_library_error(
            Subject::Instances,
            Question::Identifiers,
            inventory_assessment::query::library::LibraryRunError::CoverageIncomplete,
        );
        assert_eq!(entry.state, State::NotAssessed);
        assert_ne!(entry.state, State::Answered);
    }

    fn complete_entry() -> Entry {
        from_outcome(
            Subject::Instances,
            Question::Identifiers,
            QueryOutcome::Complete {
                columns: vec![
                    ColumnSchema::new(
                        "account_id",
                        inventory_assessment::query::q03::ScalarType::Text,
                        false,
                    ),
                    ColumnSchema::new(
                        "region",
                        inventory_assessment::query::q03::ScalarType::Text,
                        false,
                    ),
                    ColumnSchema::new(
                        "resource_id",
                        inventory_assessment::query::q03::ScalarType::Text,
                        false,
                    ),
                ],
                rows: vec![EvalRow(vec![
                    Scalar::Text(std::sync::Arc::from("111111111111")),
                    Scalar::Text(std::sync::Arc::from("us-east-1")),
                    Scalar::Text(std::sync::Arc::from("i-0123")),
                ])],
                provenance: inventory_assessment::query::q03::QueryProvenance::new(
                    "rev-1", 1, [1; 32],
                ),
            },
        )
    }

    #[test]
    fn catalog_enumerates_every_subject_and_question() {
        let entries = super::catalog();
        assert_eq!(entries.len(), Subject::ALL.len() * Question::ALL.len());
        assert_eq!(entries.len(), Subject::ALL.len() * Question::ALL.len());
        assert_eq!(entries.first().map(|entry| entry.id.as_str()), Some("Q11"));
        assert_eq!(entries.last().map(|entry| entry.id.as_str()), Some("Q205"));
        assert!(
            entries
                .iter()
                .all(|entry| entry.state == State::NotAssessed)
        );
    }

    #[test]
    fn complete_outcome_is_answered_with_rows() {
        let entry = complete_entry();
        assert_eq!(entry.state, State::Answered);
        assert_eq!(
            entry.answer.as_ref().map(|answer| answer.row_count()),
            Some(1)
        );
        assert_eq!(
            entry
                .answer
                .as_ref()
                .and_then(|answer| answer.rows.first().and_then(|row| row.first()))
                .map(String::as_str),
            Some("111111111111")
        );
    }

    fn empty_complete_entry() -> Entry {
        from_outcome(
            Subject::Instances,
            Question::Identifiers,
            QueryOutcome::Complete {
                columns: vec![
                    ColumnSchema::new(
                        "account_id",
                        inventory_assessment::query::q03::ScalarType::Text,
                        false,
                    ),
                    ColumnSchema::new(
                        "region",
                        inventory_assessment::query::q03::ScalarType::Text,
                        false,
                    ),
                    ColumnSchema::new(
                        "resource_id",
                        inventory_assessment::query::q03::ScalarType::Text,
                        false,
                    ),
                ],
                rows: Vec::new(),
                provenance: inventory_assessment::query::q03::QueryProvenance::new(
                    "rev-1", 1, [1; 32],
                ),
            },
        )
    }

    #[test]
    fn complete_capture_with_no_matching_rows_is_answered_none_found() {
        let entry = empty_complete_entry();
        assert_eq!(entry.state, State::Answered);
        assert_eq!(
            entry.answer.as_ref().map(|answer| answer.row_count()),
            Some(0)
        );
        assert!(entry.missing.starts_with("None found:"));
        assert!(entry.missing.contains("complete capture"));
        let detail = entry.detail();
        assert!(detail.contains("Answered: 0 rows, 3 columns"));
        assert!(detail.contains(entry.missing.as_str()));
        assert!(detail.contains("revision rev-1"));
        assert!(detail.contains("account_id | region | resource_id"));
        assert!(is_answerable(&entry));
        let counts = counts(&vec![entry]);
        assert_eq!(counts.answered, 1);
        assert_eq!(counts.not_assessed, 0);
        assert_eq!(counts.failed, 0);
    }

    #[test]
    fn unavailable_capture_is_not_assessed_naming_missing_data() {
        let entry = from_outcome(
            Subject::Instances,
            Question::Identifiers,
            QueryOutcome::Unavailable(
                inventory_assessment::query::q03::AsOfError::NoRevisionAtOrBefore,
            ),
        );
        assert_eq!(entry.state, State::NotAssessed);
        assert_eq!(entry.answer, None);
        assert!(entry.missing.starts_with("Missing stored data:"));
        assert!(entry.missing.contains("no committed snapshot"));
    }

    #[test]
    fn rejected_query_is_failed_not_missing_data() {
        let entry = from_outcome(
            Subject::Instances,
            Question::Identifiers,
            QueryOutcome::Rejected(inventory_assessment::query::q03::QueryReject::Parse),
        );
        assert_eq!(entry.state, State::Failed);
        assert_eq!(entry.answer, None);
        assert!(entry.missing.starts_with("rejected:"));
    }

    #[test]
    fn truncated_outcome_is_failed_and_not_assessed_is_missing_data() {
        let entry = from_outcome(
            Subject::Instances,
            Question::Identifiers,
            QueryOutcome::Truncated {
                columns: Vec::new(),
                rows: Vec::new(),
                reason: inventory_assessment::query::q03::TruncationReason::RowLimit,
                provenance: inventory_assessment::query::q03::QueryProvenance::new(
                    "rev-1", 1, [1; 32],
                ),
            },
        );
        assert_eq!(entry.state, State::Failed);
        assert!(entry.missing.contains("truncated"));
    }

    #[test]
    fn from_reason_coverage_incomplete_is_not_assessed() {
        let entry = from_reason(
            Subject::Instances,
            Question::Identifiers,
            Reason::CoverageIncomplete,
        );
        assert_eq!(entry.state, State::NotAssessed);
        assert_eq!(entry.answer, None);
        assert!(entry.missing.contains("coverage incomplete"));
    }

    #[test]
    fn from_reason_db_unavailable_is_failed() {
        let entry = from_reason(
            Subject::Instances,
            Question::Identifiers,
            Reason::DbUnavailable,
        );
        assert_eq!(entry.state, State::Failed);
        assert_eq!(entry.answer, None);
    }

    #[test]
    fn truncated_answer_is_not_shown_as_complete() {
        let entry = from_outcome(
            Subject::Instances,
            Question::Identifiers,
            QueryOutcome::Truncated {
                columns: Vec::new(),
                rows: Vec::new(),
                reason: inventory_assessment::query::q03::TruncationReason::RowLimit,
                provenance: inventory_assessment::query::q03::QueryProvenance::new(
                    "rev-1", 1, [1; 32],
                ),
            },
        );
        assert_eq!(entry.state, State::Failed);
        assert!(entry.missing.contains("truncated"));
    }

    #[test]
    fn search_and_state_narrow_the_catalog_together() {
        let entries = super::catalog();
        let all = matching(&entries, "", None).len();
        let identifiers = matching(&entries, "identifiers", None).len();
        assert_eq!(all, Subject::ALL.len() * Question::ALL.len());
        assert!(identifiers > 0 && identifiers < all);
        assert!(matching(&entries, "identifiers", Some(State::Answered)).is_empty());
    }

    #[test]
    fn a_question_that_could_not_run_shows_why_and_drops_the_old_answer() {
        let mut entry = complete_entry();
        entry.fail("the database is not connected yet".to_owned());
        assert_eq!(entry.state, State::Failed);
        assert_eq!(entry.answer, None);
        assert!(
            entry
                .detail()
                .contains("Failed: the database is not connected yet")
        );
    }

    #[test]
    fn detail_says_what_is_missing_when_not_assessed() {
        let entry = super::catalog().into_iter().next().expect("first entry");
        assert!(entry.detail().contains("Not assessed"));
        assert!(entry.detail().contains("Missing stored data"));
    }

    #[test]
    fn truncated_answer_detail_shows_failed_not_answered() {
        let entry = from_outcome(
            Subject::Instances,
            Question::Identifiers,
            QueryOutcome::Truncated {
                columns: vec![ColumnSchema::new(
                    "account_id",
                    inventory_assessment::query::q03::ScalarType::Text,
                    false,
                )],
                rows: vec![EvalRow(vec![Scalar::Text(std::sync::Arc::from(
                    "111111111111",
                ))])],
                reason: inventory_assessment::query::q03::TruncationReason::RowLimit,
                provenance: inventory_assessment::query::q03::QueryProvenance::new(
                    "rev-1", 1, [1; 32],
                ),
            },
        );
        assert_eq!(entry.state, State::Failed);
        assert!(entry.answer.is_some());
        assert!(entry.detail().contains("Failed: truncated"));
        assert!(!entry.detail().contains("Answered: 1 rows"));
        assert!(entry.detail().contains("First 1 rows only, more exist:"));
        assert!(entry.detail().contains("111111111111"));
        let entries = vec![entry];
        let counts = counts(&entries);
        assert_eq!(counts.failed, 1);
        assert_eq!(counts.answered, 0);
        assert_eq!(counts.rows, 0);
    }

    #[test]
    fn titles_are_plain_english_and_keep_the_q_number() {
        let first = super::catalog().into_iter().next().expect("first entry");
        assert_eq!(first.id, "Q11");
        assert_eq!(first.title, "EC2 instances by identifier");
        let by_account = super::catalog()
            .into_iter()
            .find(|e| e.question == Question::CountByAccount)
            .expect("count by account entry");
        assert_eq!(by_account.title, "EC2 instances by account");
        assert_eq!(by_account.id, "Q12");
    }

    #[test]
    fn every_question_is_answerable_or_names_the_missing_data() {
        for entry in super::catalog() {
            if is_answerable(&entry) {
                assert!(!entry.missing.is_empty() || entry.answer.is_some());
                assert!(
                    entry
                        .answer
                        .as_ref()
                        .is_some_and(|answer| !answer.rows.is_empty())
                );
            } else {
                assert!(entry.answer.is_none());
                assert!(entry.missing.starts_with("Missing stored data:"));
                assert!(entry.missing.contains("cannot be answered"));
            }
        }
    }
}
