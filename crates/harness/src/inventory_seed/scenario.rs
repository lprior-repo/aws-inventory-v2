mod defaults;
mod identity;
mod limits;
mod template;
#[path = "scenario/validation.rs"]
mod validation;
mod values;
use super::config::SeedError;
pub use identity::{SeedIdentity, SeedIdentityEvidence, SeedScope};
pub use template::{SeedNestedBinding, SeedTemplate, SeedValuePart};
use validation::*;

const MAX_STEPS: usize = 4096;
const MAX_INPUTS_PER_STEP: usize = 64;
const MAX_TOTAL_INPUTS: usize = 65536;
const MAX_BINDING_DEPTH: usize = 8;
const MAX_FIELD_NAME: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub struct StepId(pub u16);

impl StepId {
    pub fn new(value: u16) -> Self {
        Self(value)
    }
}

impl TryFrom<usize> for StepId {
    type Error = SeedError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        let id = u16::try_from(value)
            .map_err(|_| SeedError::Invalid("seed step id value exceeds its limit"))?;
        Ok(Self::new(id))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldPath(Vec<String>);

impl FieldPath {
    pub fn new(parts: &[&str]) -> Result<Self, SeedError> {
        if parts.is_empty() || parts.len() > MAX_BINDING_DEPTH {
            return Err(SeedError::Invalid(
                "seed field path exceeds its depth limit",
            ));
        }
        let fields = parts
            .iter()
            .map(validate_field)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self(fields))
    }

    pub fn parts(&self) -> &[String] {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SeedInputValue {
    Text(String),
    Boolean(bool),
    Integer(i64),
    PreviousOutput { step: StepId, path: FieldPath },
    Literal(inventory_core::record::Value),
    Template(SeedTemplate),
    List(Vec<SeedInputValue>),
    Structure(Vec<(String, SeedInputValue)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SeedInput {
    pub field: FieldPath,
    pub value: SeedInputValue,
}

impl SeedInput {
    pub fn new(field: FieldPath, value: SeedInputValue) -> Self {
        Self { field, value }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SeedOutputCheck {
    pub path: FieldPath,
    pub input_field: FieldPath,
}

impl SeedOutputCheck {
    pub fn new(path: FieldPath, input_field: FieldPath) -> Self {
        Self { path, input_field }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SeedStep {
    pub id: StepId,
    pub service: String,
    pub operation: String,
    pub kind: String,
    pub identity: Option<SeedIdentity>,
    pub inputs: Vec<SeedInput>,
    pub response_checks: Vec<SeedOutputCheck>,
    pub expected_identity: Option<String>,
    pub scope: SeedScope,
    /// Error code that means a dependency is not ready yet; the call is retried
    /// with a bounded delay instead of being reported as rejected.
    pub retry_on: Option<String>,
}

impl SeedStep {
    pub fn new(
        id: StepId,
        service: String,
        operation: String,
        kind: String,
        identity: impl Into<SeedIdentity>,
        inputs: Vec<SeedInput>,
    ) -> Self {
        Self {
            id,
            service,
            operation,
            kind,
            identity: Some(identity.into()),
            inputs,
            response_checks: Vec::new(),
            expected_identity: None,
            scope: SeedScope::Regional,
            retry_on: None,
        }
    }

    pub fn with_response_checks(mut self, checks: Vec<SeedOutputCheck>) -> Self {
        self.response_checks = checks;
        self
    }

    pub fn with_expected_identity(mut self, identity: String) -> Self {
        self.expected_identity = Some(identity);
        self
    }

    pub fn with_scope(mut self, scope: SeedScope) -> Self {
        self.scope = scope;
        self
    }

    pub fn with_retry_on(mut self, code: Option<String>) -> Self {
        self.retry_on = code;
        self
    }

    pub fn auxiliary(
        id: StepId,
        service: String,
        operation: String,
        inputs: Vec<SeedInput>,
    ) -> Self {
        Self {
            id,
            service,
            operation,
            inputs,
            kind: String::new(),
            identity: None,
            response_checks: Vec::new(),
            expected_identity: None,
            scope: SeedScope::Regional,
            retry_on: None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SeedRelationship {
    pub source: StepId,
    pub target: StepId,
    pub relation: String,
    pub observed_path: FieldPath,
}

impl SeedRelationship {
    pub fn new(source: StepId, target: StepId, relation: String, observed_path: FieldPath) -> Self {
        Self {
            source,
            target,
            relation,
            observed_path,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeedScenario {
    steps: Vec<SeedStep>,
    relationships: Vec<SeedRelationship>,
}

impl SeedScenario {
    pub fn new(steps: Vec<SeedStep>) -> Result<Self, SeedError> {
        Self::with_relationships(steps, Vec::new())
    }

    pub fn with_relationships(
        steps: Vec<SeedStep>,
        relationships: Vec<SeedRelationship>,
    ) -> Result<Self, SeedError> {
        validate_limits(&steps, &relationships)?;
        steps.iter().enumerate().try_for_each(validate_step)?;
        validate_relationships(&steps, &relationships)?;
        Ok(Self {
            steps,
            relationships,
        })
    }

    pub fn steps(&self) -> &[SeedStep] {
        &self.steps
    }

    pub fn relationships(&self) -> &[SeedRelationship] {
        &self.relationships
    }
}

pub fn default_scenario() -> Result<SeedScenario, SeedError> {
    defaults::scenario()
}

fn validate_limits(
    steps: &[SeedStep],
    relationships: &[SeedRelationship],
) -> Result<(), SeedError> {
    limits::validate(steps, relationships)
}
