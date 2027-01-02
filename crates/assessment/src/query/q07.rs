mod decision;

use crate::query::q03::{
    self, CompiledReadPlan, QueryBudget, QueryOutcome, ReadPlanTemplate, Scalar, ScalarType,
    SnapshotSchema, SnapshotTables,
};
use std::{fmt, ptr};
use tokio_util::sync::CancellationToken;

pub const MAX_DEFINITIONS: usize = 16;
pub const MAX_PARAMETERS: usize = 16;
pub const MAX_EXAMPLES: usize = 8;
pub const MAX_EXAMPLE_BYTES: usize = 4_096;
pub const MAX_PARAMETER_NAME_BYTES: usize = 64;
pub const MAX_REQUIRED_RELATIONS: usize = 64;
pub const MAX_VALUE_BYTES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QueryId(u32);

impl QueryId {
    pub fn new(value: u32) -> Result<Self, QueryIdError> {
        if decision::query_id_is_valid(value) {
            Ok(Self(value))
        } else {
            Err(QueryIdError::Invalid)
        }
    }

    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for QueryId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Q{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum QueryIdError {
    #[error("query identifier must be nonzero")]
    Invalid,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RelationId(String);

impl RelationId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Region(String);

impl Region {
    pub fn new(value: impl Into<String>) -> Result<Self, RegionError> {
        let inner_value = value.into();
        if region_is_valid(&inner_value) {
            Ok(Self(inner_value))
        } else {
            Err(RegionError::Invalid)
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RegionError {
    #[error("region identifier is invalid")]
    Invalid,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterName(String);

impl ParameterName {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedParameterType {
    Region,
    Text,
    Integer,
    Boolean,
    TimestampMillis,
}

impl NamedParameterType {
    fn scalar_type(self) -> ScalarType {
        match self {
            Self::Region | Self::Text => ScalarType::Text,
            Self::Integer => ScalarType::Integer,
            Self::Boolean => ScalarType::Boolean,
            Self::TimestampMillis => ScalarType::TimestampMillis,
        }
    }

    fn binding_kind(self) -> decision::ParameterValueKind {
        match self {
            Self::Region => decision::ParameterValueKind::Region,
            Self::Text => decision::ParameterValueKind::Text,
            Self::Integer => decision::ParameterValueKind::Integer,
            Self::Boolean => decision::ParameterValueKind::Boolean,
            Self::TimestampMillis => decision::ParameterValueKind::TimestampMillis,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParameterDefinition {
    pub name: ParameterName,
    pub value_type: NamedParameterType,
}

impl ParameterDefinition {
    pub fn new(name: impl Into<String>, value_type: NamedParameterType) -> Self {
        Self {
            name: ParameterName::new(name),
            value_type,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedQueryExample {
    pub label: String,
    pub description: String,
    bindings: Vec<NamedValue>,
}

impl NamedQueryExample {
    pub fn new(
        label: impl Into<String>,
        description: impl Into<String>,
        bindings: Vec<NamedValue>,
    ) -> Self {
        Self {
            label: label.into(),
            description: description.into(),
            bindings,
        }
    }

    #[must_use]
    pub fn bindings(&self) -> &[NamedValue] {
        &self.bindings
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueryAction {
    ReadOnly,
    Unsupported(String),
}

pub struct NamedQueryInput {
    id: QueryId,
    name: String,
    version: u16,
    action: QueryAction,
    sql: String,
    parameters: Vec<ParameterDefinition>,
    required_relations: Vec<RelationId>,
    examples: Vec<NamedQueryExample>,
}

impl NamedQueryInput {
    pub fn new(
        id: QueryId,
        name: impl Into<String>,
        version: u16,
        action: QueryAction,
        sql: impl Into<String>,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            version,
            action,
            sql: sql.into(),
            parameters: Vec::new(),
            required_relations: Vec::new(),
            examples: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_parameters(mut self, parameters: Vec<ParameterDefinition>) -> Self {
        self.parameters = parameters;
        self
    }

    #[must_use]
    pub fn with_required_relations(mut self, required_relations: Vec<RelationId>) -> Self {
        self.required_relations = required_relations;
        self
    }

    #[must_use]
    pub fn with_examples(mut self, examples: Vec<NamedQueryExample>) -> Self {
        self.examples = examples;
        self
    }
}

pub struct NamedQueryDefinition {
    id: QueryId,
    name: String,
    version: u16,
    action: QueryAction,
    parameters: Vec<ParameterDefinition>,
    required_relations: Vec<RelationId>,
    examples: Vec<NamedQueryExample>,
    sql: String,
    template: ReadPlanTemplate,
}

impl fmt::Debug for NamedQueryDefinition {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NamedQueryDefinition")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("version", &self.version)
            .field("action", &self.action)
            .field("parameters", &self.parameters)
            .field("required_relations", &self.required_relations)
            .field("examples", &self.examples)
            .field("sql", &self.sql)
            .field("plan_hash", &self.template.fingerprint())
            .finish()
    }
}

impl NamedQueryDefinition {
    pub fn new(
        input: NamedQueryInput,
        schema: &SnapshotSchema,
    ) -> Result<Self, DefinitionBuildError> {
        let ast = q03::parse_read_ast(&input.sql, q03::AstLimits::default())?;
        let template = q03::compile_read_plan_template(ast, schema)?;
        Ok(Self {
            id: input.id,
            name: input.name,
            version: input.version,
            action: input.action,
            sql: input.sql,
            parameters: input.parameters,
            required_relations: input.required_relations,
            examples: input.examples,
            template,
        })
    }

    read_fields! {
        value id: QueryId;
        borrow name: &str;
        value version: u16;
        borrow action: &QueryAction;
        borrow parameters: &[ParameterDefinition];
        borrow required_relations: &[RelationId];
        borrow examples: &[NamedQueryExample];
        borrow sql: &str;
    }
    #[must_use]
    pub fn plan_hash(&self) -> [u8; 32] {
        self.template.fingerprint()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum DefinitionBuildError {
    #[error("named query SQL was rejected: {0}")]
    Query(#[from] q03::QueryReject),
}

pub struct QueryCatalog<'a> {
    definitions: &'a [NamedQueryDefinition],
    schema: &'a SnapshotSchema,
}

impl<'a> QueryCatalog<'a> {
    #[must_use]
    pub fn new(definitions: &'a [NamedQueryDefinition], schema: &'a SnapshotSchema) -> Self {
        Self {
            definitions,
            schema,
        }
    }

    #[must_use]
    pub fn definitions(&self) -> &[NamedQueryDefinition] {
        self.definitions
    }
}

pub struct ValidatedQueryCatalog<'a> {
    definitions: Vec<NamedQueryDefinition>,
    schema: &'a SnapshotSchema,
}

impl<'a> ValidatedQueryCatalog<'a> {
    pub fn new(
        definitions: Vec<NamedQueryDefinition>,
        schema: &'a SnapshotSchema,
    ) -> Result<Self, NamedQueryError> {
        let resolved_definitions = admit_catalog_definitions(definitions, schema)?;
        Ok(Self {
            definitions: resolved_definitions,
            schema,
        })
    }

    pub fn replace(
        &mut self,
        definitions: Vec<NamedQueryDefinition>,
    ) -> Result<(), NamedQueryError> {
        let resolved_definitions = admit_catalog_definitions(definitions, self.schema)?;
        self.definitions = resolved_definitions;
        Ok(())
    }

    #[must_use]
    pub fn definitions(&self) -> &[NamedQueryDefinition] {
        &self.definitions
    }

    pub fn open_session<'catalog, 'snapshot>(
        &'catalog self,
        tables: &'snapshot SnapshotTables,
    ) -> Result<NamedQuerySession<'catalog, 'snapshot, 'a>, NamedQueryRunError> {
        if tables.schema() != self.schema {
            return Err(NamedQueryRunError::SnapshotSchemaMismatch);
        }
        Ok(NamedQuerySession {
            catalog: self,
            tables,
        })
    }

    pub async fn run(
        &self,
        request: &ValidatedQueryRequest<'_>,
    ) -> Result<QueryOutcome, NamedQueryRunError> {
        let id = request.id;
        let supplied = request.supplied;
        let tables = request.tables;
        let cancel = request.cancel;
        if tables.schema() != self.schema {
            return Err(NamedQueryRunError::SnapshotSchemaMismatch);
        }
        let definition =
            find_definition(&self.definitions, id).ok_or(NamedQueryRunError::UnknownId(id))?;
        run_validated_named_query(
            &ValidatedNamedQuery { definition },
            supplied,
            tables,
            request.budget.clone(),
            cancel,
        )
        .await
    }
}

pub struct ValidatedQueryRequest<'a> {
    pub id: QueryId,
    pub supplied: &'a [NamedValue],
    pub tables: &'a SnapshotTables,
    pub budget: QueryBudget,
    pub cancel: &'a CancellationToken,
}

pub struct NamedQuerySession<'catalog, 'snapshot, 'schema> {
    catalog: &'catalog ValidatedQueryCatalog<'schema>,
    tables: &'snapshot SnapshotTables,
}

impl NamedQuerySession<'_, '_, '_> {
    pub async fn run(
        &self,
        id: QueryId,
        supplied: &[NamedValue],
        budget: QueryBudget,
        cancel: &CancellationToken,
    ) -> Result<QueryOutcome, NamedQueryRunError> {
        self.catalog
            .run(&ValidatedQueryRequest {
                id,
                supplied,
                tables: self.tables,
                budget,
                cancel,
            })
            .await
    }
}

#[derive(Clone, Debug)]
pub struct ValidatedNamedQuery<'a> {
    definition: &'a NamedQueryDefinition,
}

impl ValidatedNamedQuery<'_> {
    #[must_use]
    pub fn id(&self) -> QueryId {
        self.definition.id
    }
    #[must_use]
    pub fn version(&self) -> u16 {
        self.definition.version
    }
    #[must_use]
    pub fn name(&self) -> &str {
        &self.definition.name
    }
    #[must_use]
    pub fn plan_hash(&self) -> [u8; 32] {
        self.definition.plan_hash()
    }
    #[must_use]
    pub fn required_relations(&self) -> &[RelationId] {
        &self.definition.required_relations
    }
    #[must_use]
    pub fn sql(&self) -> &str {
        self.definition.sql()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NamedQueryError {
    #[error("query catalog exceeds definition limit")]
    CatalogLimit,
    #[error("duplicate query identifier {0}")]
    DuplicateId(QueryId),
    #[error("definition is not registered in this catalog")]
    NotRegistered,
    #[error("unsupported query action")]
    UnsupportedAction,
    #[error("unsupported query version {0}")]
    UnsupportedVersion(u16),
    #[error("query name is invalid or exceeds its byte limit")]
    InvalidName,
    #[error("query parameter schema exceeds its bound")]
    ParameterLimit,
    #[error("invalid parameter name")]
    InvalidParameterName,
    #[error("duplicate parameter name {0}")]
    DuplicateParameter(String),
    #[error("required relation list is invalid")]
    InvalidRelations,
    #[error("declared relation dependencies differ from the compiled query")]
    DependencyMismatch,
    #[error("parameter schema does not match compiled placeholder types")]
    ParameterSchemaMismatch,
    #[error("examples exceed count or byte limits")]
    ExampleLimit,
    #[error("example bindings are invalid: {0}")]
    InvalidExampleBindings(#[from] BindError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NamedValue {
    Region { name: ParameterName, value: Region },
    Text { name: ParameterName, value: String },
    Integer { name: ParameterName, value: i64 },
    Boolean { name: ParameterName, value: bool },
    TimestampMillis { name: ParameterName, value: i64 },
}

impl NamedValue {
    pub fn region(name: impl Into<String>, value: Region) -> Self {
        Self::Region {
            name: ParameterName::new(name),
            value,
        }
    }

    pub fn text(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self::Text {
            name: ParameterName::new(name),
            value: value.into(),
        }
    }

    pub fn integer(name: impl Into<String>, value: i64) -> Self {
        Self::Integer {
            name: ParameterName::new(name),
            value,
        }
    }

    pub fn boolean(name: impl Into<String>, value: bool) -> Self {
        Self::Boolean {
            name: ParameterName::new(name),
            value,
        }
    }

    pub fn timestamp_millis(name: impl Into<String>, value: i64) -> Self {
        Self::TimestampMillis {
            name: ParameterName::new(name),
            value,
        }
    }

    fn name(&self) -> &ParameterName {
        match self {
            Self::Region { name, .. }
            | Self::Text { name, .. }
            | Self::Integer { name, .. }
            | Self::Boolean { name, .. }
            | Self::TimestampMillis { name, .. } => name,
        }
    }

    fn binding_kind(&self) -> decision::ParameterValueKind {
        match self {
            Self::Region { .. } => decision::ParameterValueKind::Region,
            Self::Text { .. } => decision::ParameterValueKind::Text,
            Self::Integer { .. } => decision::ParameterValueKind::Integer,
            Self::Boolean { .. } => decision::ParameterValueKind::Boolean,
            Self::TimestampMillis { .. } => decision::ParameterValueKind::TimestampMillis,
        }
    }

    fn to_scalar(&self) -> Scalar {
        match self {
            Self::Region { value, .. } => Scalar::Text(value.as_str().into()),
            Self::Text { value, .. } => Scalar::Text(value.as_str().into()),
            Self::Integer { value, .. } => Scalar::Integer(*value),
            Self::Boolean { value, .. } => Scalar::Boolean(*value),
            Self::TimestampMillis { value, .. } => Scalar::TimestampMillis(*value),
        }
    }

    fn text_len(&self) -> usize {
        match self {
            Self::Region { value, .. } => value.as_str().len(),
            Self::Text { value, .. } => value.len(),
            Self::Integer { .. } | Self::Boolean { .. } | Self::TimestampMillis { .. } => 0,
        }
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct BoundReadPlan {
        id: QueryId => value,
        version: u16 => value,
        plan_hash: [u8; 32] => value,
        plan: CompiledReadPlan,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BindError {
    #[error("missing named parameter {0}")]
    MissingParameter(String),
    #[error("duplicate named parameter {0}")]
    DuplicateParameter(String),
    #[error("unexpected named parameter {0}")]
    UnexpectedParameter(String),
    #[error("named parameter {0} has the wrong type")]
    WrongType(String),
    #[error("named parameter values exceed a bound")]
    ValueLimit,
    #[error("could not reserve memory for bounded bindings")]
    Allocation,
    #[error("compiled plan rejected typed bindings: {0}")]
    PlanBinding(#[from] q03::BindError),
}

pub fn validate_named_query<'definition, 'catalog>(
    definition: &'definition NamedQueryDefinition,
    catalog: &QueryCatalog<'catalog>,
) -> Result<ValidatedNamedQuery<'definition>, NamedQueryError> {
    validate_catalog_definitions(catalog.definitions, catalog.schema)?;
    if !catalog
        .definitions
        .iter()
        .any(|entry| ptr::eq(entry, definition))
    {
        return Err(NamedQueryError::NotRegistered);
    }
    Ok(ValidatedNamedQuery { definition })
}

fn find_definition(
    definitions: &[NamedQueryDefinition],
    id: QueryId,
) -> Option<&NamedQueryDefinition> {
    super::q08::find_definition_position(definitions, id.get())
        .and_then(|position| definitions.get(position))
}

fn admit_catalog_definitions(
    definitions: Vec<NamedQueryDefinition>,
    schema: &SnapshotSchema,
) -> Result<Vec<NamedQueryDefinition>, NamedQueryError> {
    validate_catalog_definitions(&definitions, schema)?;
    Ok(definitions)
}

fn validate_catalog_definitions(
    definitions: &[NamedQueryDefinition],
    schema: &SnapshotSchema,
) -> Result<(), NamedQueryError> {
    if definitions.len() > MAX_DEFINITIONS {
        return Err(NamedQueryError::CatalogLimit);
    }
    for (index, definition) in definitions.iter().enumerate() {
        if definitions
            .iter()
            .skip(index.saturating_add(1))
            .any(|later| later.id() == definition.id())
        {
            return Err(NamedQueryError::DuplicateId(definition.id()));
        }
        validate_definition(definition, schema)?;
    }
    Ok(())
}

fn validate_definition(
    definition: &NamedQueryDefinition,
    schema: &SnapshotSchema,
) -> Result<(), NamedQueryError> {
    if !matches!(&definition.action, QueryAction::ReadOnly) {
        return Err(NamedQueryError::UnsupportedAction);
    }
    if !decision::version_is_supported(definition.version) {
        return Err(NamedQueryError::UnsupportedVersion(definition.version));
    }
    if definition.name.is_empty() || definition.name.len() > 128 || !definition.name.is_ascii() {
        return Err(NamedQueryError::InvalidName);
    }
    validate_parameter_schema(definition)?;
    validate_relation_declarations(definition, schema)?;
    if definition.template.parameter_types().len() != definition.parameters.len()
        || !definition
            .template
            .parameter_types()
            .iter()
            .zip(&definition.parameters)
            .all(|(actual, declared)| *actual == declared.value_type.scalar_type())
    {
        return Err(NamedQueryError::ParameterSchemaMismatch);
    }
    validate_examples(definition)?;
    let validated = ValidatedNamedQuery { definition };
    for example in &definition.examples {
        bind_named_query(&validated, example.bindings())
            .map_err(NamedQueryError::InvalidExampleBindings)?;
    }
    Ok(())
}

fn validate_parameter_schema(definition: &NamedQueryDefinition) -> Result<(), NamedQueryError> {
    if definition.parameters.len() > MAX_PARAMETERS {
        return Err(NamedQueryError::ParameterLimit);
    }
    for (index, parameter) in definition.parameters.iter().enumerate() {
        let name = parameter.name.as_str();
        if !decision::identifier_is_valid(name.as_bytes(), MAX_PARAMETER_NAME_BYTES) {
            return Err(NamedQueryError::InvalidParameterName);
        }
        if definition
            .parameters
            .iter()
            .skip(index.saturating_add(1))
            .any(|next| next.name == parameter.name)
        {
            return Err(NamedQueryError::DuplicateParameter(name.to_owned()));
        }
    }
    Ok(())
}

fn validate_relation_declarations(
    definition: &NamedQueryDefinition,
    schema: &SnapshotSchema,
) -> Result<(), NamedQueryError> {
    if definition.required_relations.len() > MAX_REQUIRED_RELATIONS {
        return Err(NamedQueryError::InvalidRelations);
    }
    for (index, relation) in definition.required_relations.iter().enumerate() {
        if !decision::identifier_is_valid(relation.as_str().as_bytes(), 128)
            || schema.relation(relation.as_str()).is_none()
            || definition
                .required_relations
                .iter()
                .skip(index.saturating_add(1))
                .any(|later| later.as_str().eq_ignore_ascii_case(relation.as_str()))
        {
            return Err(NamedQueryError::InvalidRelations);
        }
    }
    let dependencies = definition.template.dependencies();
    if dependencies.len() > MAX_REQUIRED_RELATIONS {
        return Err(NamedQueryError::InvalidRelations);
    }
    if dependencies.iter().any(|dependency| {
        !schema
            .relation(&dependency.relation)
            .is_some_and(|relation| {
                dependency.columns.iter().all(|column| {
                    relation
                        .columns
                        .iter()
                        .any(|known| known.name.eq_ignore_ascii_case(column))
                })
            })
    }) {
        return Err(NamedQueryError::InvalidRelations);
    }
    if definition.required_relations.iter().any(|relation| {
        !dependencies
            .iter()
            .any(|dependency| dependency.relation.eq_ignore_ascii_case(relation.as_str()))
    }) || dependencies.iter().any(|dependency| {
        !definition
            .required_relations
            .iter()
            .any(|relation| dependency.relation.eq_ignore_ascii_case(relation.as_str()))
    }) {
        return Err(NamedQueryError::DependencyMismatch);
    }
    Ok(())
}

fn validate_examples(definition: &NamedQueryDefinition) -> Result<(), NamedQueryError> {
    if definition.examples.len() > MAX_EXAMPLES {
        return Err(NamedQueryError::ExampleLimit);
    }
    let mut total = 0usize;
    for example in &definition.examples {
        if example.bindings().len() > MAX_PARAMETERS {
            return Err(NamedQueryError::InvalidExampleBindings(
                BindError::ValueLimit,
            ));
        }
        if example.label.is_empty()
            || example.label.len() > 128
            || example.description.len() > MAX_EXAMPLE_BYTES
        {
            return Err(NamedQueryError::ExampleLimit);
        }
        total = total
            .checked_add(example.label.len())
            .and_then(|n| n.checked_add(example.description.len()))
            .filter(|n| *n <= MAX_EXAMPLES * MAX_EXAMPLE_BYTES)
            .ok_or(NamedQueryError::ExampleLimit)?;
    }
    Ok(())
}

fn validate_supplied_bindings(
    expected: &[ParameterDefinition],
    supplied: &[NamedValue],
) -> Result<(), BindError> {
    if supplied.len() > MAX_PARAMETERS {
        return Err(BindError::ValueLimit);
    }
    for (index, value) in supplied.iter().enumerate() {
        if !decision::identifier_is_valid(
            value.name().as_str().as_bytes(),
            MAX_PARAMETER_NAME_BYTES,
        ) || value.text_len() > MAX_VALUE_BYTES
        {
            return Err(BindError::ValueLimit);
        }
        if supplied
            .iter()
            .skip(index.saturating_add(1))
            .any(|next| next.name() == value.name())
        {
            return Err(BindError::DuplicateParameter(
                value.name().as_str().to_owned(),
            ));
        }
        let binding_decision = expected
            .iter()
            .find(|parameter| parameter.name == *value.name())
            .map_or(
                decision::ParameterBindingDecision::Unexpected,
                |parameter| {
                    decision::decide_parameter_binding(
                        true,
                        true,
                        decision::parameter_names_match(
                            parameter.name.as_str().as_bytes(),
                            value.name().as_str().as_bytes(),
                        ),
                        parameter.value_type.binding_kind() == value.binding_kind(),
                    )
                },
            );
        match binding_decision {
            decision::ParameterBindingDecision::Unexpected => {
                return Err(BindError::UnexpectedParameter(
                    value.name().as_str().to_owned(),
                ));
            }
            decision::ParameterBindingDecision::WrongType => {
                return Err(BindError::WrongType(value.name().as_str().to_owned()));
            }
            decision::ParameterBindingDecision::Missing
            | decision::ParameterBindingDecision::Bound => {}
        }
    }
    Ok(())
}

pub fn bind_named_query(
    query: &ValidatedNamedQuery<'_>,
    supplied: &[NamedValue],
) -> Result<BoundReadPlan, BindError> {
    let expected = &query.definition.parameters;
    validate_supplied_bindings(expected, supplied)?;
    let mut scalars = crate::try_vec_exact(expected.len(), BindError::Allocation)?;
    for parameter in expected {
        let mut matching = supplied
            .iter()
            .filter(|value| value.name() == &parameter.name);
        let first = matching.next();
        if matching.next().is_some() {
            return Err(BindError::DuplicateParameter(
                parameter.name.as_str().to_owned(),
            ));
        }
        let (supplied_name, supplied_kind, supplied_value) = match first {
            Some(value) => (
                value.name().as_str().as_bytes(),
                value.binding_kind(),
                Some(value),
            ),
            None => (&[][..], decision::ParameterValueKind::Text, None),
        };
        let names_match =
            decision::parameter_names_match(parameter.name.as_str().as_bytes(), supplied_name);
        match decision::decide_parameter_binding(
            true,
            supplied_value.is_some(),
            names_match,
            parameter.value_type.binding_kind() == supplied_kind,
        ) {
            decision::ParameterBindingDecision::Missing => {
                return Err(BindError::MissingParameter(
                    parameter.name.as_str().to_owned(),
                ));
            }
            decision::ParameterBindingDecision::Unexpected => {
                return Err(BindError::UnexpectedParameter(
                    parameter.name.as_str().to_owned(),
                ));
            }
            decision::ParameterBindingDecision::WrongType => {
                return Err(BindError::WrongType(parameter.name.as_str().to_owned()));
            }
            decision::ParameterBindingDecision::Bound => {
                if let Some(value) = supplied_value {
                    scalars.push(value.to_scalar());
                }
            }
        }
    }
    let plan = query.definition.template.bind(&scalars)?;
    Ok(BoundReadPlan {
        id: query.definition.id,
        version: query.definition.version,
        plan_hash: query.definition.plan_hash(),
        plan,
    })
}

fn region_is_valid(region: &str) -> bool {
    decision::region_is_valid(region.as_bytes())
}

#[derive(Debug, thiserror::Error)]
pub enum NamedQueryRunError {
    #[error("snapshot schema differs from the validated named-query catalog")]
    SnapshotSchemaMismatch,
    #[error("named query is unavailable: {0}")]
    UnknownId(QueryId),
    #[error("named query validation failed: {0}")]
    Validation(#[from] NamedQueryError),
    #[error("named query binding failed: {0}")]
    Binding(#[from] BindError),
}

async fn run_validated_named_query(
    validated: &ValidatedNamedQuery<'_>,
    supplied: &[NamedValue],
    tables: &SnapshotTables,
    budget: QueryBudget,
    cancel: &CancellationToken,
) -> Result<QueryOutcome, NamedQueryRunError> {
    let bound = bind_named_query(validated, supplied)?;
    Ok(q03::execute_snapshot(tables, &bound.plan, budget, cancel).await)
}

pub async fn run_named_query(
    catalog: &QueryCatalog<'_>,
    id: QueryId,
    supplied: &[NamedValue],
    tables: &SnapshotTables,
    budget: QueryBudget,
    cancel: &CancellationToken,
) -> Result<QueryOutcome, NamedQueryRunError> {
    validate_catalog_definitions(catalog.definitions, catalog.schema)
        .map_err(NamedQueryRunError::Validation)?;
    let definition =
        find_definition(catalog.definitions, id).ok_or(NamedQueryRunError::UnknownId(id))?;
    let validated = ValidatedNamedQuery { definition };
    run_validated_named_query(&validated, supplied, tables, budget, cancel).await
}
