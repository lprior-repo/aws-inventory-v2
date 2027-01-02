macro_rules! inventory_pack {
    (registered $subject:ident) => {
        inventory_pack!($subject);
        pub const SUBJECT: super::Subject = super::Subject::$subject;
        pub use new as register;
    };
    ($subject:ident) => {
        pub const QUESTIONS: [super::Question; 5] = super::Question::ALL;

        pub fn new(
            schema: &super::SnapshotSchema,
        ) -> Result<super::InventoryPack<'_>, super::LibraryBuildError> {
            super::InventoryPack::new(super::Subject::$subject, schema)
        }
    };
}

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
pub mod capture;
pub mod capture_decision;
pub mod decision;
mod decision_core;
pub mod projection;
pub mod run;
pub mod subject_fields;

use crate::query::{
    q03::{ColumnSchema, QueryBudget, QueryOutcome, ScalarType, SnapshotSchema},
    q07::{
        self, NamedParameterType, NamedQueryDefinition, NamedQueryExample, NamedQueryInput,
        NamedValue, ParameterDefinition, QueryAction, QueryId, QueryIdError, RelationId,
        ValidatedQueryCatalog, ValidatedQueryRequest,
    },
};
pub use decision_core::Question;
pub use projection::{CoverageReport, Subject};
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

impl Question {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures
        value == subject.query_id_base().saturating_add(self.ordinal()),
    ))]
    #[cfg_attr(flux, flux::sig(fn(Question, Subject) -> u32))]
    #[must_use]
    pub const fn id_value(self, subject: Subject) -> u32 {
        subject.query_id_base().saturating_add(self.ordinal())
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
    pub input_units: &'static str,
    pub eligibility: &'static str,
    pub result_schema: &'static [ResultColumn],
}

const fn text_column(name: &'static str, nullable: bool) -> ResultColumn {
    ResultColumn {
        name,
        scalar_type: "text",
        nullable,
    }
}

const ACCOUNT: ResultColumn = text_column("account_id", false);
const REGION: ResultColumn = text_column("region", false);
const RESOURCE: ResultColumn = text_column("resource_id", false);
const COUNT: ResultColumn = ResultColumn {
    name: "resource_count",
    scalar_type: "integer",
    nullable: false,
};
const ID_COLUMNS: [ResultColumn; 3] = [ACCOUNT, REGION, RESOURCE];
const ACCOUNT_COUNT_COLUMNS: [ResultColumn; 2] = [ACCOUNT, COUNT];
const REGION_COUNT_COLUMNS: [ResultColumn; 2] = [REGION, COUNT];
const STATE_COLUMNS: [ResultColumn; 4] = [ACCOUNT, REGION, text_column("state", true), COUNT];
const MISSING_COLUMNS: [ResultColumn; 4] = [
    ACCOUNT,
    REGION,
    RESOURCE,
    text_column("detail_missing_reason", true),
];

impl Question {
    #[must_use]
    pub fn documentation(self) -> QuestionDocumentation {
        self.documentation_for(Subject::Instances)
    }

    #[must_use]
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
        QuestionDocumentation {
            stable_name: self.slug(),
            input_units: subject_input_units(subject),
            eligibility: self.subject_eligibility(subject, eligibility),
            result_schema,
        }
    }

    fn subject_eligibility(self, subject: Subject, eligibility: &'static str) -> &'static str {
        match (subject, self) {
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
                "Groups observed Amazon ECS cluster status values from the native status (`status`) field; unavailable status values are excluded, while complete detail with absent `status` forms a NULL group, and absent `status` with incomplete detail is unobserved and excluded."
            }
            (Subject::Backups, Self::ByState) => {
                "Groups observed AWS Backup native vaultType classification values (vault kind, not lifecycle state); absent or unavailable classification evidence is excluded."
            }
            (Subject::Certificates, Self::ByState) => {
                "Groups observed ACM certificate Status lifecycle values (ISSUED, PENDING_VALIDATION, EXPIRED); absent or unavailable status evidence is excluded."
            }
            (Subject::LoadBalancers, Self::ByState) => {
                "Groups observed native ELB State.Code lifecycle text values projected from the catalog-validated nested text path; unavailable state evidence is excluded, while a complete capture with an absent State.Code produces an observed NULL state group."
            }
            (Subject::Endpoints, Self::ByState) => {
                "Groups observed text values from the catalog-backed native EC2 VPC endpoint State field; absent or unavailable state evidence is excluded."
            }
            (Subject::NatGateways, Self::ByState) => {
                "Groups observed native EC2 NAT gateway State values projected from the catalog-validated State field (for example available, pending, failed); unavailable state evidence is excluded, while a complete capture with an absent State field produces an observed NULL state group."
            }
            (Subject::LogGroups, Self::ByState) => {
                "Groups observed CloudWatch Logs logGroupClass storage classification (STANDARD, INFREQUENT_ACCESS, DELIVERY), not lifecycle or status; absent or unavailable values are excluded."
            }
            (Subject::Databases, Self::ByState) => {
                "Groups observed Amazon RDS DBInstanceStatus lifecycle values (for example available, modifying, backing-up) from the catalog-backed native status field; unavailable status values are excluded, while a complete capture with an absent status field produces a NULL state group."
            }
            (Subject::Clusters, Self::ByState) => {
                "Groups observed text values from the catalog-backed native EKS cluster `status` field (ACTIVE, CREATING, DELETING, FAILED, UPDATING); absent or unavailable status evidence is excluded."
            }
            _ => eligibility,
        }
    }
}

fn subject_input_units(subject: Subject) -> &'static str {
    match subject {
        Subject::Buckets => {
            "account_id: UTF-8 cloud account identifier; scope region: UTF-8 captured inventory scope selector (global for ListBuckets); empty binding means no filter. BucketRegion is a separate native location classification. No numeric units."
        }
        Subject::Addresses => {
            "account_id: UTF-8 cloud account identifier; region: UTF-8 AWS region identifier used for account/Region scope selection; the EIP association classification is separate. No numeric units."
        }
        Subject::LoadBalancers => {
            "account_id: UTF-8 cloud account identifier; region: UTF-8 AWS region identifier; resource identity is the captured native LoadBalancerArn text; empty binding means no filter. No numeric units."
        }
        Subject::Instances
        | Subject::Volumes
        | Subject::Snapshots
        | Subject::Vpcs
        | Subject::Subnets
        | Subject::NatGateways
        | Subject::Databases
        | Subject::Clusters
        | Subject::Functions
        | Subject::Queues
        | Subject::Topics
        | Subject::Containers
        | Subject::LogGroups
        | Subject::Backups
        | Subject::Certificates
        | Subject::Endpoints
        | Subject::Stacks => {
            "account_id: UTF-8 cloud account identifier; region: UTF-8 AWS region identifier; empty binding means no filter. No numeric units."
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
}

#[derive(Clone, Debug)]
pub struct InventoryRunOptions<'a> {
    pub account: Option<&'a str>,
    pub region: Option<&'a str>,
    pub budget: QueryBudget,
    pub cancel: &'a CancellationToken,
}

impl<'a> InventoryRunOptions<'a> {
    #[must_use]
    pub const fn new(
        account: Option<&'a str>,
        region: Option<&'a str>,
        budget: QueryBudget,
        cancel: &'a CancellationToken,
    ) -> Self {
        Self {
            account,
            region,
            budget,
            cancel,
        }
    }
}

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

    #[must_use]
    pub const fn subject(&self) -> Subject {
        self.subject
    }

    #[must_use]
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

    #[must_use]
    pub fn documentation(&self, question: Question) -> QuestionDocumentation {
        question.documentation_for(self.subject)
    }

    pub async fn run(
        &self,
        question: Question,
        projection: &projection::BoundProjection,
        options: &InventoryRunOptions<'_>,
    ) -> Result<QueryOutcome, LibraryRunError> {
        projection.admitted(self.subject, options.account, options.region)?;
        let id = self.query_id(question).map_err(LibraryRunError::QueryId)?;
        let mut supplied = Vec::new();
        supplied
            .try_reserve_exact(3)
            .map_err(|_| LibraryRunError::Allocation)?;
        supplied.push(NamedValue::text(
            "account_id",
            options.account.unwrap_or(""),
        ));
        supplied.push(NamedValue::text("region", options.region.unwrap_or("")));
        supplied.push(NamedValue::text("kind", self.subject.catalog_kind()));
        Ok(self
            .catalog
            .run(&ValidatedQueryRequest {
                id,
                supplied: &supplied,
                tables: projection.tables(),
                budget: options.budget.clone(),
                cancel: options.cancel,
            })
            .await?)
    }
}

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

    #[must_use]
    pub fn packs(&self) -> &[InventoryPack<'schema>] {
        &self.packs
    }

    #[must_use]
    pub fn pack(&self, subject: Subject) -> Option<&InventoryPack<'schema>> {
        self.packs.iter().find(|pack| pack.subject == subject)
    }

    pub async fn run(
        &self,
        subject: Subject,
        question: Question,
        projection: &projection::BoundProjection,
        options: &InventoryRunOptions<'_>,
    ) -> Result<QueryOutcome, LibraryRunError> {
        let pack = self
            .pack(subject)
            .ok_or(LibraryRunError::UnknownSubject(subject))?;
        pack.run(question, projection, options).await
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(value => ensures
    value == u32::from(subject.pack_number()) * 10 + question.ordinal(),
))]
#[cfg_attr(flux, flux::sig(fn(subject: Subject, question: Question) -> u32[question.id_value(subject)]))]
#[must_use]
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
