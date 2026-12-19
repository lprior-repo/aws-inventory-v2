//! Public offline inventory questions built on the validated named-query catalog.
//!
//! Every question uses the captured `inventory_resources` relation. Its inputs are
//! account IDs and AWS regions (plain UTF-8 identifiers); SQL result schemas and
//! evidence eligibility are published in [`QuestionDocumentation`].

pub mod ailib01;
pub mod ailib02;
pub mod ailib03;
pub mod ailib04;
pub mod ailib05;
pub mod ailib06;
pub mod ailib07;
pub mod ailib08;
pub mod ailib09;
pub mod ailib10;
pub mod ailib11;
pub mod ailib12;
pub mod ailib13;
pub mod ailib14;
pub mod ailib15;
pub mod ailib16;
pub mod ailib17;
pub mod ailib18;
pub mod ailib19;
pub mod ailib20;
pub mod decision;
pub mod projection;

use crate::query::{
    q03::{
        ColumnSchema, QueryBudget, QueryOutcome, Scalar, ScalarType, SnapshotError, SnapshotSchema,
        SnapshotTable, SnapshotTables,
    },
    q07::{
        self, NamedParameterType, NamedQueryDefinition, NamedQueryExample, NamedQueryInput,
        NamedValue, ParameterDefinition, QueryAction, QueryId, QueryIdError, RelationId,
        ValidatedQueryCatalog,
    },
};
pub use projection::{CoverageReport, Subject};
use projection::ScopeStatus;
use tokio_util::sync::CancellationToken;

pub const INVENTORY_RELATION: &str = "inventory_resources";
pub const INVENTORY_COLUMNS: [(&str, ScalarType, bool); 8] = [
    ("account_id", ScalarType::Text, false),
    ("region", ScalarType::Text, false),
    ("kind", ScalarType::Text, false),
    ("resource_id", ScalarType::Text, false),
    ("state", ScalarType::Text, true),
    ("state_observed", ScalarType::Boolean, false),
    ("details_complete", ScalarType::Boolean, false),
    ("detail_missing_reason", ScalarType::Text, true),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Question {
    Identifiers,
    CountByAccount,
    CountByRegion,
    ByState,
    MissingDetails,
}

impl Question {
    pub const ALL: [Self; 5] = [
        Self::Identifiers,
        Self::CountByAccount,
        Self::CountByRegion,
        Self::ByState,
        Self::MissingDetails,
    ];

    pub const fn ordinal(self) -> u32 {
        match self {
            Self::Identifiers => 1,
            Self::CountByAccount => 2,
            Self::CountByRegion => 3,
            Self::ByState => 4,
            Self::MissingDetails => 5,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures
        value == u32::from(subject.pack_number()) * 10 + self.ordinal(),
    ))]
    #[cfg_attr(flux, flux::sig(fn(Question, Subject) -> u32))]
    pub const fn id_value(self, subject: Subject) -> u32 {
        (subject.pack_number() as u32) * 10 + self.ordinal()
    }

    const fn slug(self) -> &'static str {
        match self {
            Self::Identifiers => "identifiers",
            Self::CountByAccount => "count_by_account",
            Self::CountByRegion => "count_by_region",
            Self::ByState => "by_state",
            Self::MissingDetails => "missing_details",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResultColumn {
    pub name: &'static str,
    pub scalar_type: &'static str,
    pub nullable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuestionDocumentation {
    pub stable_name: &'static str,
    /// Values are UTF-8 account IDs and region names; SQL binds them as text.
    pub input_units: &'static str,
    /// Eligibility is a complete captured subject scope; partial/unavailable scope is unknown.
    pub eligibility: &'static str,
    pub result_schema: &'static [ResultColumn],
}

const ID_COLUMNS: [ResultColumn; 3] = [
    ResultColumn {
        name: "account_id",
        scalar_type: "text",
        nullable: false,
    },
    ResultColumn {
        name: "region",
        scalar_type: "text",
        nullable: false,
    },
    ResultColumn {
        name: "resource_id",
        scalar_type: "text",
        nullable: false,
    },
];
const ACCOUNT_COUNT_COLUMNS: [ResultColumn; 2] = [
    ResultColumn {
        name: "account_id",
        scalar_type: "text",
        nullable: false,
    },
    ResultColumn {
        name: "resource_count",
        scalar_type: "integer",
        nullable: false,
    },
];
const REGION_COUNT_COLUMNS: [ResultColumn; 2] = [
    ResultColumn {
        name: "region",
        scalar_type: "text",
        nullable: false,
    },
    ResultColumn {
        name: "resource_count",
        scalar_type: "integer",
        nullable: false,
    },
];
const STATE_COLUMNS: [ResultColumn; 4] = [
    ResultColumn {
        name: "account_id",
        scalar_type: "text",
        nullable: false,
    },
    ResultColumn {
        name: "region",
        scalar_type: "text",
        nullable: false,
    },
    ResultColumn {
        name: "state",
        scalar_type: "text",
        nullable: true,
    },
    ResultColumn {
        name: "resource_count",
        scalar_type: "integer",
        nullable: false,
    },
];
const MISSING_COLUMNS: [ResultColumn; 4] = [
    ResultColumn {
        name: "account_id",
        scalar_type: "text",
        nullable: false,
    },
    ResultColumn {
        name: "region",
        scalar_type: "text",
        nullable: false,
    },
    ResultColumn {
        name: "resource_id",
        scalar_type: "text",
        nullable: false,
    },
    ResultColumn {
        name: "detail_missing_reason",
        scalar_type: "text",
        nullable: true,
    },
];

impl Question {
    pub fn documentation(self) -> QuestionDocumentation {
        self.documentation_for(Subject::Instances)
    }

    pub fn documentation_for(self, subject: Subject) -> QuestionDocumentation {
        let (result_schema, eligibility) = match self {
            Self::Identifiers => (
                &ID_COLUMNS[..],
                "Only resources in fully covered matching account/region scopes; sorted by account, region, resource ID.",
            ),
            Self::CountByAccount => (
                &ACCOUNT_COUNT_COLUMNS[..],
                "Counts resources in fully covered subject scopes; optional account and region filters narrow the selection.",
            ),
            Self::CountByRegion => (
                &REGION_COUNT_COLUMNS[..],
                "Counts resources in fully covered subject scopes; optional account and region filters narrow the selection.",
            ),
            Self::ByState => (
                &STATE_COLUMNS[..],
                "Groups observed subject-specific state or classification values in fully covered matching scopes; unavailable values are excluded, while an observed absent field may produce a NULL state group.",
            ),
            Self::MissingDetails => (
                &MISSING_COLUMNS[..],
                "Lists explicit incomplete detail evidence in fully covered matching scopes; unavailable scopes are rejected, not empty.",
            ),
        };
        let eligibility = match (subject, self) {
            (Subject::Buckets, Self::ByState) => {
                "Groups captured S3 BucketRegion location classification in fully covered matching scopes; not lifecycle state. Rows with unavailable classification evidence are excluded."
            }
            (Subject::Addresses, Self::ByState) => {
                "Groups derived EIP association classification: associated when association identifiers are present, unassociated only when all identifiers are absent and detail capture is complete; otherwise evidence is excluded."
            }
            (Subject::Queues, Self::ByState) => {
                "Groups SQS FIFO classification from Attributes.FifoQueue (`true` = fifo, `false` = standard); this is not lifecycle state, and unavailable values are excluded."
            }
            (Subject::Topics, Self::ByState) => {
                "Groups SNS FIFO classification from Attributes.FifoTopic (`true` = fifo, `false` = standard); this is not lifecycle state, and unavailable values are excluded."
            }
            (Subject::Containers, Self::ByState) => {
                "Groups observed Amazon ECS cluster status values from the native status field; unavailable status values are excluded."
            }
            (Subject::Backups, Self::ByState) => {
                "Groups observed AWS Backup native vaultType classification values (vault kind, not lifecycle state); absent or unavailable classification evidence is excluded."
            }
            (Subject::Certificates, Self::ByState) => {
                "Groups observed ACM certificate Status lifecycle values (ISSUED, PENDING_VALIDATION, EXPIRED); absent or unavailable status evidence is excluded."
            }
            (Subject::Endpoints, Self::ByState) => {
                "Groups observed text values from the catalog-backed native EC2 VPC endpoint State field; absent or unavailable state evidence is excluded."
            }
            (Subject::LogGroups, Self::ByState) => {
                "Groups observed CloudWatch Logs logGroupClass storage classification (STANDARD, INFREQUENT_ACCESS, DELIVERY), not lifecycle or status; absent or unavailable values are excluded."
            }
            _ => eligibility,
        };
        let input_units = match subject {
            Subject::Buckets => {
                "account_id: UTF-8 cloud account identifier; scope region: UTF-8 captured inventory scope selector (global for ListBuckets); empty binding means no filter. BucketRegion is a separate native location classification. No numeric units."
            }
            Subject::Addresses => {
                "account_id: UTF-8 cloud account identifier; region: UTF-8 AWS region identifier used for account/Region scope selection; the EIP association classification is separate. No numeric units."
            }
            _ => {
                "account_id: UTF-8 cloud account identifier; region: UTF-8 AWS region identifier; empty binding means no filter. No numeric units."
            }
        };
        QuestionDocumentation {
            stable_name: self.slug(),
            input_units,
            eligibility,
            result_schema,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LibraryBuildError {
    #[error("inventory query identifier was invalid: {0}")]
    QueryId(#[from] QueryIdError),
    #[error("inventory query definition was rejected: {0}")]
    Definition(#[from] q07::DefinitionBuildError),
    #[error("inventory query catalog was rejected: {0}")]
    Catalog(#[from] q07::NamedQueryError),
    #[error("could not reserve bounded inventory library storage")]
    Allocation,
}

#[derive(Debug, thiserror::Error)]
pub enum LibraryRunError {
    #[error("requested inventory subject is not registered")]
    UnknownSubject(Subject),
    #[error("captured inventory coverage is incomplete or unavailable for this selection")]
    CoverageIncomplete,
    #[error("named inventory query failed: {0}")]
    Query(#[from] q07::NamedQueryRunError),
    #[error("could not reserve bounded inventory query bindings")]
    Allocation,
    #[error("inventory query identifier was invalid: {0}")]
    QueryId(#[from] QueryIdError),
    #[error("captured inventory scope table was rejected: {0}")]
    Snapshot(#[from] SnapshotError),
}

/// One subject's catalog. Catalogs remain per-pack because Q07 intentionally
/// bounds each validated catalog to sixteen definitions.
pub struct InventoryPack<'schema> {
    subject: Subject,
    catalog: ValidatedQueryCatalog<'schema>,
}

impl<'schema> InventoryPack<'schema> {
    pub fn new(
        subject: Subject,
        schema: &'schema SnapshotSchema,
    ) -> Result<Self, LibraryBuildError> {
        let mut definitions = Vec::new();
        definitions
            .try_reserve_exact(Question::ALL.len())
            .map_err(|_| LibraryBuildError::Allocation)?;
        for question in Question::ALL {
            definitions.push(build_definition(subject, question, schema)?);
        }
        let catalog = ValidatedQueryCatalog::new(definitions, schema)?;
        Ok(Self { subject, catalog })
    }

    pub const fn subject(&self) -> Subject {
        self.subject
    }

    pub fn definitions(&self) -> &[NamedQueryDefinition] {
        self.catalog.definitions()
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(id => ensures
        id.is_ok() ==> id.as_ref().map(|value| value.get() == question.id_value(self.subject)).unwrap_or(false),
    ))]
    #[cfg_attr(flux, flux::sig(fn(&InventoryPack<'schema>, Question) -> Result<QueryId, QueryIdError>))]
    pub fn query_id(&self, question: Question) -> Result<QueryId, QueryIdError> {
        QueryId::new(query_id_value(self.subject, question))
    }

    pub fn documentation(&self, question: Question) -> QuestionDocumentation {
        question.documentation_for(self.subject)
    }

    /// Executes one named offline question after the single, proof-bridged
    /// coverage admission decision. Empty account/region binds mean unfiltered.
    pub async fn run(
        &self,
        question: Question,
        tables: &SnapshotTables,
        coverage: &CoverageReport,
        account: Option<&str>,
        region: Option<&str>,
        budget: QueryBudget,
        cancel: &CancellationToken,
    ) -> Result<QueryOutcome, LibraryRunError> {
        if !coverage_admitted(coverage, self.subject, account, region) {
            return Err(LibraryRunError::CoverageIncomplete);
        }
        let covered = covered_inventory_tables(tables, coverage, self.subject.catalog_kind())?;
        let id = self.query_id(question).map_err(LibraryRunError::QueryId)?;
        let mut supplied = Vec::new();
        supplied
            .try_reserve_exact(3)
            .map_err(|_| LibraryRunError::Allocation)?;
        supplied.push(NamedValue::text("account_id", account.unwrap_or("")));
        supplied.push(NamedValue::text("region", region.unwrap_or("")));
        supplied.push(NamedValue::text("kind", self.subject.catalog_kind()));
        Ok(self
            .catalog
            .run(id, &supplied, &covered, budget, cancel)
            .await?)
    }
}

const ACCOUNT_COLUMN: usize = 0;
const REGION_COLUMN: usize = 1;
const KIND_COLUMN: usize = 2;

fn row_cell_text(row: &[Scalar], index: usize) -> Option<&str> {
    match row.get(index) {
        Some(Scalar::Text(value)) => Some(value),
        _ => None,
    }
}

/// Rebuilds the captured relation so every row entering a question sits in a
/// complete scope for this subject's exact native kind. Rows whose account and
/// region scope is absent, partial, or failed are dropped before aggregation,
/// which keeps removed coverage from leaking unverified rows or invented zeros.
fn covered_inventory_tables(
    tables: &SnapshotTables,
    coverage: &CoverageReport,
    catalog_kind: &str,
) -> Result<SnapshotTables, LibraryRunError> {
    let Some(source) = tables
        .tables()
        .iter()
        .find(|table| table.name().eq_ignore_ascii_case(INVENTORY_RELATION))
    else {
        return Ok(tables.clone());
    };
    let complete_scopes = coverage
        .scopes()
        .iter()
        .filter(|scope| {
            decision::native_kind_equality(scope.kind().as_str(), catalog_kind)
                && scope.status() == ScopeStatus::Complete
        })
        .map(|scope| (scope.account().as_str(), scope.region().as_str()))
        .collect::<Vec<_>>();
    let rows = source
        .rows()
        .iter()
        .filter(|row| {
            row_cell_text(row, KIND_COLUMN)
                .is_some_and(|kind| decision::native_kind_equality(kind, catalog_kind))
        })
        .filter(|row| {
            let account = row_cell_text(row, ACCOUNT_COLUMN).unwrap_or_default();
            let region = row_cell_text(row, REGION_COLUMN).unwrap_or_default();
            let scope_complete = complete_scopes.iter().any(|(scope_account, scope_region)| {
                account == *scope_account && region == *scope_region
            });
            decision::row_coverage_covered(scope_complete, true)
        })
        .cloned()
        .collect();
    let table = SnapshotTable::new(INVENTORY_RELATION, rows);
    SnapshotTables::new(
        tables.schema().clone(),
        vec![table],
        tables.provenance().clone(),
    )
    .map_err(LibraryRunError::Snapshot)
}

/// The public twenty-subject registry. Each entry uses the same captured row
/// schema but carries a distinct kind-bound query set and stable query IDs.
pub struct InventoryLibrary<'schema> {
    packs: Vec<InventoryPack<'schema>>,
}

impl<'schema> InventoryLibrary<'schema> {
    pub fn new(schema: &'schema SnapshotSchema) -> Result<Self, LibraryBuildError> {
        let mut packs = Vec::new();
        packs
            .try_reserve_exact(Subject::ALL.len())
            .map_err(|_| LibraryBuildError::Allocation)?;
        for subject in Subject::ALL {
            packs.push(InventoryPack::new(subject, schema)?);
        }
        Ok(Self { packs })
    }

    pub fn packs(&self) -> &[InventoryPack<'schema>] {
        &self.packs
    }

    pub fn pack(&self, subject: Subject) -> Option<&InventoryPack<'schema>> {
        self.packs.iter().find(|pack| pack.subject == subject)
    }

    pub async fn run(
        &self,
        subject: Subject,
        question: Question,
        tables: &SnapshotTables,
        coverage: &CoverageReport,
        account: Option<&str>,
        region: Option<&str>,
        budget: QueryBudget,
        cancel: &CancellationToken,
    ) -> Result<QueryOutcome, LibraryRunError> {
        let pack = self
            .pack(subject)
            .ok_or(LibraryRunError::UnknownSubject(subject))?;
        pack.run(question, tables, coverage, account, region, budget, cancel)
            .await
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == decision::coverage_complete(coverage, subject, account, region),))]
#[cfg_attr(flux, flux::sig(fn(coverage: &CoverageReport, subject: Subject, account: Option<&str>, region: Option<&str>) -> bool[decision::coverage_complete(coverage, subject, account, region)]))]
pub(crate) fn coverage_admitted(
    coverage: &CoverageReport,
    subject: Subject,
    account: Option<&str>,
    region: Option<&str>,
) -> bool {
    decision::coverage_complete(coverage, subject, account, region)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(value => ensures
    value == u32::from(subject.pack_number()) * 10 + question.ordinal(),
))]
#[cfg_attr(flux, flux::sig(fn(subject: Subject, question: Question) -> u32[question.id_value(subject)]))]
pub fn query_id_value(subject: Subject, question: Question) -> u32 {
    question.id_value(subject)
}

fn build_definition(
    subject: Subject,
    question: Question,
    schema: &SnapshotSchema,
) -> Result<NamedQueryDefinition, LibraryBuildError> {
    let id = QueryId::new(query_id_value(subject, question))?;
    let name = format!("ailib{:02}.{}", subject.pack_number(), question.slug());
    let sql = sql_for(question);
    let input = NamedQueryInput::new(id, name, 1, QueryAction::ReadOnly, sql)
        .with_parameters(vec![
            ParameterDefinition::new("account_id", NamedParameterType::Text),
            ParameterDefinition::new("region", NamedParameterType::Text),
            ParameterDefinition::new("kind", NamedParameterType::Text),
        ])
        .with_required_relations(vec![RelationId::new(INVENTORY_RELATION)])
        .with_examples(vec![NamedQueryExample::new(
            "catalog-contract-v1",
            catalog_description(subject, question),
            vec![
                NamedValue::text("account_id", "123456789012"),
                NamedValue::text("region", "us-east-1"),
                NamedValue::text("kind", subject.catalog_kind()),
            ],
        )]);
    Ok(NamedQueryDefinition::new(input, schema)?)
}

fn catalog_description(subject: Subject, question: Question) -> String {
    let documentation = question.documentation_for(subject);
    let schema = documentation
        .result_schema
        .iter()
        .map(|column| {
            let nullability = if column.nullable { "NULL" } else { "NOT NULL" };
            format!(
                "{} {} {}",
                column.name,
                column.scalar_type.to_ascii_uppercase(),
                nullability
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let eligibility = documentation.eligibility;
    let result_schema = &schema;
    format!(
        "Native kind: {}; Input units: {}; Eligibility: {}; SQL result schema: {}.",
        subject.native_kind(),
        documentation.input_units,
        eligibility,
        result_schema,
    )
}

fn sql_for(question: Question) -> &'static str {
    match question {
        Question::Identifiers => {
            "SELECT account_id, region, resource_id FROM inventory_resources WHERE ($1 = '' OR account_id = $1) AND ($2 = '' OR region = $2) AND kind = $3 ORDER BY account_id, region, resource_id"
        }
        Question::CountByAccount => {
            "SELECT account_id, COUNT(*) AS resource_count FROM inventory_resources WHERE ($1 = '' OR account_id = $1) AND ($2 = '' OR region = $2) AND kind = $3 GROUP BY account_id ORDER BY account_id"
        }
        Question::CountByRegion => {
            "SELECT region, COUNT(*) AS resource_count FROM inventory_resources WHERE ($1 = '' OR account_id = $1) AND ($2 = '' OR region = $2) AND kind = $3 GROUP BY region ORDER BY region"
        }
        Question::ByState => {
            "SELECT account_id, region, state, COUNT(*) AS resource_count FROM inventory_resources WHERE ($1 = '' OR account_id = $1) AND ($2 = '' OR region = $2) AND kind = $3 AND state_observed = TRUE GROUP BY account_id, region, state ORDER BY account_id, region, state"
        }
        Question::MissingDetails => {
            "SELECT account_id, region, resource_id, detail_missing_reason FROM inventory_resources WHERE ($1 = '' OR account_id = $1) AND ($2 = '' OR region = $2) AND kind = $3 AND details_complete = FALSE ORDER BY account_id, region, resource_id"
        }
    }
}

pub fn inventory_snapshot_schema() -> Result<SnapshotSchema, crate::query::q03::SchemaError> {
    use crate::query::q03::RelationSchema;
    let columns = INVENTORY_COLUMNS
        .iter()
        .map(|(name, scalar_type, nullable)| ColumnSchema::new(*name, *scalar_type, *nullable))
        .collect();
    SnapshotSchema::new(vec![RelationSchema::new(INVENTORY_RELATION, columns)])
}

#[cfg(test)]
mod tests;
