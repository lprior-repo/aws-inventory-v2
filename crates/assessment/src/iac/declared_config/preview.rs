use super::{
    DeclaredConfigError, DeclaredConfigSource, DeclaredConfiguration, DeclaredValue, RawValue,
    RawValueKind, UnknownReason, normalize_declared_configuration_for_source,
};
use crate::iac::{
    cdk_assembly::{ArtifactFile, AssemblyError, MAX_MANIFEST_BYTES, parse_cloud_assembly},
    cloudformation_resources::{
        LogicalId, MAX_TEMPLATE_BYTES, PhysicalId, TemplateError, declaration_for,
        has_cloudformation_intrinsic_key, unsupported_root,
    },
    pulumi_export::{MAX_EXPORT_BYTES, PulumiError, parse_pulumi_export_value},
    terraform_coverage::MAX_STATE_BYTES,
    terraform_state::{TfMode, TfResource, TfStateError, parse_tf_state},
};
use decode::{DecodeError, Decoded};
use serde_json::{Map, Value};
use std::borrow::Cow;
use std::cell::Cell;
use std::collections::BTreeMap;
use thiserror::Error;
pub(in crate::iac) mod decode;
mod terraform;

const MAX_PREVIEW_BYTES: usize = 16 * 1024 * 1024;
const MAX_PREVIEW_NODES: usize = 4096;
const MAX_PREVIEW_VALUE_BYTES: usize = 16 * 1024;
const MAX_PREVIEW_DEPTH: usize = 8;
const MAX_PREVIEW_CDK_FILES: usize = 4096;
const MAX_PREVIEW_CDK_ID_BYTES: usize = MAX_PREVIEW_BYTES;
const MAX_PREVIEW_CDK_PATH_SEGMENTS: usize = 256 * 1024;
const MAX_PREVIEW_CDK_PATH_KEY_BYTES: usize = 4 * 1024 * 1024;
const MAX_PREVIEW_CDK_VALUE_NODES: usize = 65_536;
const PULUMI_SIGNATURE_KEY: &str = "4dabf18193072939515e22adb298388d";
const PULUMI_CHECKPOINT_SECRET: &str = "1b47061264138c4ac30d75fd1eb44270";
const PULUMI_OUTPUT_SIGNATURE: &str = "d0e6a833031e9bbcd3f4e8bde6ca49a4";
const PULUMI_COMPUTED_PLACEHOLDER: &str = "04da6b54-80e4-46f7-96ec-b56ff0331ba9";

#[derive(Clone, Copy, Debug)]
pub enum DeclaredConfigPreviewInput<'a> {
    CloudFormation(&'a [u8]),
    Cdk {
        manifest: &'a [u8],
        files: &'a [ArtifactFile<'a>],
    },
    Terraform(&'a [u8]),
    OpenTofu(&'a [u8]),
    Pulumi(&'a [u8]),
}

record! {
    #[derive(Clone, Debug, PartialEq)]
    pub struct DeclaredConfigPreview {
        declaration_id: String => borrow &str,
        physical_id: Option<String>,
        deployable: bool,
        configuration: DeclaredConfiguration => borrow &DeclaredConfiguration,
        source: DeclaredConfigSource => value,
    }
}

impl DeclaredConfigPreview {
    #[must_use]
    pub fn identity(&self) -> DeclaredIdentity<'_> {
        let resource_id = self.physical_id.as_deref();
        let authority = match (self.deployable, &self.source, resource_id) {
            (false, _, _) => DeclaredIdentityAuthority::NonDeployable,
            (true, DeclaredConfigSource::CloudFormation, Some(id)) => {
                DeclaredIdentityAuthority::CloudFormationPhysicalId(DeclaredPhysicalId::new(id))
            }
            (true, DeclaredConfigSource::Cdk, Some(id)) => {
                DeclaredIdentityAuthority::CdkPhysicalId(DeclaredPhysicalId::new(id))
            }
            (true, DeclaredConfigSource::Terraform, Some(id)) => {
                DeclaredIdentityAuthority::TerraformManagedId(DeclaredPhysicalId::new(id))
            }
            (true, DeclaredConfigSource::OpenTofu, Some(id)) => {
                DeclaredIdentityAuthority::OpenTofuManagedId(DeclaredPhysicalId::new(id))
            }
            (true, DeclaredConfigSource::PulumiCustom, Some(id)) => {
                DeclaredIdentityAuthority::PulumiCustomId(DeclaredPhysicalId::new(id))
            }
            _ => DeclaredIdentityAuthority::Missing,
        };
        DeclaredIdentity {
            authority,
            resource_id,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeclaredPhysicalId<'a>(&'a str);

impl<'a> DeclaredPhysicalId<'a> {
    #[must_use]
    pub fn new(value: &'a str) -> Self {
        Self(value)
    }

    #[must_use]
    pub fn as_str(&self) -> &'a str {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclaredIdentityAuthority<'a> {
    CloudFormationPhysicalId(DeclaredPhysicalId<'a>),
    CdkPhysicalId(DeclaredPhysicalId<'a>),
    TerraformManagedId(DeclaredPhysicalId<'a>),
    OpenTofuManagedId(DeclaredPhysicalId<'a>),
    PulumiCustomId(DeclaredPhysicalId<'a>),
    Missing,
    Invalid,
    NonDeployable,
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct DeclaredIdentity<'a> {
        authority: DeclaredIdentityAuthority<'a> => value,
        resource_id: Option<&'a str> => value,
    }
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum DeclaredConfigPreviewError {
    #[error("source bytes exceed the preview limit")]
    InputLimitExceeded,
    #[error("source bytes are inconsistent with the validated ingestion result")]
    MalformedSource,
    #[error("CloudFormation template is invalid: {0}")]
    CloudFormation(TemplateError),
    #[error("CDK assembly is invalid: {0}")]
    CdkAssembly(AssemblyError),
    #[error("CDK template is invalid: {0}")]
    CdkTemplate(TemplateError),
    #[error("Terraform state is invalid: {0}")]
    Terraform(TfStateError),
    #[error("OpenTofu state is invalid: {0}")]
    OpenTofu(TfStateError),
    #[error("Pulumi export is invalid: {0}")]
    Pulumi(PulumiError),
    #[error("declared configuration is invalid: {0}")]
    Configuration(#[from] DeclaredConfigError),
}

#[derive(Clone, Copy)]
enum Encoding<'a> {
    CloudFormation,
    Pulumi(&'a PulumiDecodeBudget<'a>),
}

struct PulumiDecodeBudget<'a> {
    root: &'a Value,
    remaining_nodes: Cell<Option<usize>>,
}

impl PulumiDecodeBudget<'_> {
    fn charge_plaintext_nodes(
        &self,
        text: &str,
        depth: usize,
        budget: &mut ConfigBudget,
    ) -> Result<(), UnknownReason> {
        let remaining = match self.remaining_nodes.get() {
            Some(remaining) => remaining,
            None => remaining_pulumi_document_nodes(self.root, MAX_PREVIEW_NODES)
                .ok_or(UnknownReason::ValueLimitExceeded)?,
        };
        let limit = remaining.min(MAX_PREVIEW_NODES.saturating_sub(budget.nodes));
        let mut left = limit;
        let result = preflight_plaintext(text, depth, &mut left);
        let spent = limit.saturating_sub(left);
        self.remaining_nodes
            .set(Some(remaining.saturating_sub(spent)));
        budget.nodes = budget.nodes.saturating_add(spent);
        result
    }
}

struct ConfigBudget {
    nodes: usize,
    bytes: usize,
    remaining_nested_plaintext_bytes: usize,
}

impl ConfigBudget {
    fn new(
        decoded: &Decoded,
        properties: &Map<String, Value>,
    ) -> Result<Self, DeclaredConfigPreviewError> {
        if properties.len() > MAX_PREVIEW_NODES {
            return Err(DeclaredConfigError::TooManyProperties.into());
        }
        for key in properties.keys() {
            super::validate_property_path(key)
                .map_err(DeclaredConfigPreviewError::Configuration)?;
        }
        let bytes = properties
            .keys()
            .try_fold(0usize, |total, key| total.checked_add(key.len()))
            .ok_or(DeclaredConfigError::ConfigurationLimitExceeded)?;
        let remaining = MAX_PREVIEW_VALUE_BYTES
            .checked_sub(bytes)
            .ok_or(DeclaredConfigError::ConfigurationLimitExceeded)?;
        let remaining_nested_plaintext_bytes = properties
            .values()
            .try_fold(remaining, |item_remaining, value| {
                remaining_value_bytes(decoded, value, item_remaining)
            })
            .ok_or(DeclaredConfigError::ConfigurationLimitExceeded)?;
        Ok(Self {
            nodes: properties.len(),
            bytes,
            remaining_nested_plaintext_bytes,
        })
    }

    fn include_node(&mut self, bytes: usize) -> Result<(), UnknownReason> {
        let nodes = self
            .nodes
            .checked_add(1)
            .filter(|nodes| *nodes <= MAX_PREVIEW_NODES)
            .ok_or(UnknownReason::ValueLimitExceeded)?;
        let total_bytes = self
            .bytes
            .checked_add(bytes)
            .filter(|item_bytes| *item_bytes <= MAX_PREVIEW_VALUE_BYTES)
            .ok_or(UnknownReason::ValueLimitExceeded)?;
        self.nodes = nodes;
        self.bytes = total_bytes;
        Ok(())
    }
}

pub fn preview_declared_configurations(
    input: DeclaredConfigPreviewInput<'_>,
) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError> {
    match input {
        DeclaredConfigPreviewInput::CloudFormation(bytes) => preview_cloudformation(bytes),
        DeclaredConfigPreviewInput::Cdk { manifest, files } => preview_cdk(manifest, files),
        DeclaredConfigPreviewInput::Terraform(bytes) => preview_terraform(bytes),
        DeclaredConfigPreviewInput::OpenTofu(bytes) => preview_opentofu(bytes),
        DeclaredConfigPreviewInput::Pulumi(bytes) => preview_pulumi(bytes),
    }
}

fn preview_cloudformation(
    bytes: &[u8],
) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError> {
    let mut output = Vec::new();
    append_template_previews(
        &mut output,
        bytes,
        (
            DeclaredConfigSource::CloudFormation,
            DeclaredConfigPreviewError::CloudFormation,
        ),
        None,
        |logical_id, physical_id, configuration| {
            Ok(DeclaredConfigPreview {
                declaration_id: logical_id.as_str().to_owned(),
                physical_id: physical_id.map(|id| id.as_str().to_owned()),
                deployable: true,
                configuration,
                source: DeclaredConfigSource::CloudFormation,
            })
        },
    )?;
    Ok(output.into_boxed_slice())
}

fn append_template_previews<T>(
    output: &mut Vec<T>,
    bytes: &[u8],
    origin: (
        DeclaredConfigSource,
        fn(TemplateError) -> DeclaredConfigPreviewError,
    ),
    mut cdk_budget: Option<&mut CdkProjectionBudget>,
    mut project: impl FnMut(
        LogicalId,
        Option<&PhysicalId>,
        DeclaredConfiguration,
    ) -> Result<T, DeclaredConfigError>,
) -> Result<(), DeclaredConfigPreviewError> {
    let (source, source_error) = origin;
    if bytes.len() > MAX_TEMPLATE_BYTES {
        return Err(source_error(TemplateError::LimitExceeded));
    }
    let decoded = decode::decode(bytes).map_err(|error| match error {
        DecodeError::DuplicateField | DecodeError::Malformed => {
            source_error(TemplateError::MalformedJson)
        }
        DecodeError::InputLimitExceeded => error.into(),
    })?;
    let root = decoded
        .root()
        .as_object()
        .ok_or_else(|| source_error(TemplateError::NotObject))?;
    if unsupported_root(root) {
        return Err(DeclaredConfigPreviewError::MalformedSource);
    }
    let resources = root
        .get("Resources")
        .and_then(Value::as_object)
        .ok_or_else(|| source_error(TemplateError::MissingOrInvalidResources))?;
    if resources.len() > MAX_PREVIEW_NODES.saturating_sub(output.len()) {
        return Err(DeclaredConfigError::TooManyProperties.into());
    }
    output
        .try_reserve(resources.len())
        .map_err(|_| DeclaredConfigError::ConfigurationLimitExceeded)?;
    for (id, row) in resources {
        let declaration = declaration_for(id, row).map_err(source_error)?;
        let properties = property_map(row, "Properties")?;
        if row
            .as_object()
            .is_some_and(has_cloudformation_intrinsic_key)
            || has_cloudformation_intrinsic_key(properties)
        {
            return Err(DeclaredConfigPreviewError::MalformedSource);
        }
        let budget = ConfigBudget::new(&decoded, properties)?;
        if let Some(present_cdk_budget) = cdk_budget.as_deref_mut() {
            present_cdk_budget.charge(properties, budget.bytes)?;
        }
        let configuration = normalize_properties(
            &decoded,
            (source, declaration.resource_type.as_str()),
            properties,
            Encoding::CloudFormation,
            budget,
        )?;
        output.push(project(
            declaration.logical_id,
            declaration.physical_id.as_ref(),
            configuration,
        )?);
    }
    Ok(())
}

struct CdkProjectionBudget {
    remaining_segments: usize,
    remaining_key_bytes: usize,
    remaining_value_nodes: usize,
}

impl CdkProjectionBudget {
    fn new() -> Self {
        Self {
            remaining_segments: MAX_PREVIEW_CDK_PATH_SEGMENTS,
            remaining_key_bytes: MAX_PREVIEW_CDK_PATH_KEY_BYTES,
            remaining_value_nodes: MAX_PREVIEW_CDK_VALUE_NODES,
        }
    }

    fn charge(
        &mut self,
        properties: &Map<String, Value>,
        key_bytes: usize,
    ) -> Result<(), DeclaredConfigError> {
        let remaining_key_bytes = self
            .remaining_key_bytes
            .checked_sub(key_bytes)
            .ok_or(DeclaredConfigError::ConfigurationLimitExceeded)?;
        let remaining_segments = properties
            .keys()
            .try_fold(self.remaining_segments, |remaining, key| {
                remaining.checked_sub(key.split('.').count())
            })
            .ok_or(DeclaredConfigError::ConfigurationLimitExceeded)?;
        let remaining_value_nodes = self
            .remaining_value_nodes
            .checked_sub(properties.len())
            .and_then(|remaining| {
                properties
                    .values()
                    .try_fold(remaining, |item_remaining, value| {
                        remaining_projected_cdk_nodes(value, 0, item_remaining)
                    })
            })
            .ok_or(DeclaredConfigError::ConfigurationLimitExceeded)?;
        self.remaining_segments = remaining_segments;
        self.remaining_key_bytes = remaining_key_bytes;
        self.remaining_value_nodes = remaining_value_nodes;
        Ok(())
    }
}

fn remaining_projected_cdk_nodes(value: &Value, depth: usize, remaining: usize) -> Option<usize> {
    let mut resolved = remaining;
    let mut pending = vec![(value, depth)];
    while let Some((current, current_depth)) = pending.pop() {
        resolved = remaining_projected_cdk_node(&mut pending, current, current_depth, resolved)?;
    }
    Some(resolved)
}

fn remaining_projected_cdk_node<'a>(
    pending: &mut Vec<(&'a Value, usize)>,
    value: &'a Value,
    depth: usize,
    remaining: usize,
) -> Option<usize> {
    let resolved_remaining = remaining.checked_sub(1)?;
    if depth >= MAX_PREVIEW_DEPTH {
        return Some(resolved_remaining);
    }
    let child_depth = depth.checked_add(1)?;
    match value {
        Value::Array(values) => {
            for child in values.iter().rev() {
                pending.push((child, child_depth));
            }
            Some(resolved_remaining)
        }
        Value::Object(values) if encoded_unknown(values, Encoding::CloudFormation).is_none() => {
            for child in values.values().rev() {
                pending.push((child, child_depth));
            }
            Some(resolved_remaining)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => {
            Some(resolved_remaining)
        }
    }
}

struct PendingCdkPreview<'a> {
    stack_id: &'a str,
    logical_id: LogicalId,
    id_bytes: usize,
    physical_id: Option<String>,
    configuration: DeclaredConfiguration,
}

impl<'a> PendingCdkPreview<'a> {
    fn new(
        remaining_id_bytes: &mut usize,
        stack_id: &'a str,
        logical_id: LogicalId,
        physical_id: Option<String>,
        configuration: DeclaredConfiguration,
    ) -> Result<Self, DeclaredConfigError> {
        let id_bytes = stack_id
            .len()
            .checked_add(1)
            .and_then(|bytes| bytes.checked_add(logical_id.as_str().len()))
            .ok_or(DeclaredConfigError::ConfigurationLimitExceeded)?;
        *remaining_id_bytes = remaining_id_bytes
            .checked_sub(id_bytes)
            .ok_or(DeclaredConfigError::ConfigurationLimitExceeded)?;
        Ok(Self {
            stack_id,
            logical_id,
            id_bytes,
            physical_id,
            configuration,
        })
    }

    fn finish(self) -> Result<DeclaredConfigPreview, DeclaredConfigError> {
        let mut declaration_id = String::new();
        declaration_id
            .try_reserve_exact(self.id_bytes)
            .map_err(|_| DeclaredConfigError::ConfigurationLimitExceeded)?;
        declaration_id.push_str(self.stack_id);
        declaration_id.push('/');
        declaration_id.push_str(self.logical_id.as_str());
        Ok(DeclaredConfigPreview {
            declaration_id,
            physical_id: self.physical_id,
            deployable: true,
            configuration: self.configuration,
            source: DeclaredConfigSource::Cdk,
        })
    }
}

fn preview_cdk(
    manifest: &[u8],
    files: &[ArtifactFile<'_>],
) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError> {
    if manifest.len() > MAX_MANIFEST_BYTES {
        return Err(DeclaredConfigPreviewError::CdkAssembly(
            AssemblyError::LimitExceeded,
        ));
    }
    check_bytes(manifest)?;
    if files.len() > MAX_PREVIEW_CDK_FILES {
        return Err(DeclaredConfigPreviewError::CdkAssembly(
            AssemblyError::LimitExceeded,
        ));
    }
    let total = files.iter().try_fold(manifest.len(), |size, file| {
        size.checked_add(file.path.len())?
            .checked_add(file.bytes.len())
    });
    if total.is_none_or(|size| size > MAX_PREVIEW_BYTES) {
        return Err(DeclaredConfigPreviewError::InputLimitExceeded);
    }
    let stacks =
        parse_cloud_assembly(manifest, files).map_err(DeclaredConfigPreviewError::CdkAssembly)?;
    let mut pending = Vec::new();
    let mut remaining_id_bytes = MAX_PREVIEW_CDK_ID_BYTES;
    let mut projection_budget = CdkProjectionBudget::new();
    for stack in stacks.iter() {
        let artifact = stack
            .as_ref()
            .map_err(|_| DeclaredConfigPreviewError::MalformedSource)?;
        append_template_previews(
            &mut pending,
            artifact.template_bytes,
            (
                DeclaredConfigSource::Cdk,
                DeclaredConfigPreviewError::CdkTemplate,
            ),
            Some(&mut projection_budget),
            |logical_id, physical_id, configuration| {
                PendingCdkPreview::new(
                    &mut remaining_id_bytes,
                    artifact.artifact_id.as_str(),
                    logical_id,
                    physical_id.map(|id| id.as_str().to_owned()),
                    configuration,
                )
            },
        )?;
    }
    let mut output = crate::try_vec_exact(
        pending.len(),
        DeclaredConfigError::ConfigurationLimitExceeded,
    )?;
    for preview in pending {
        output.push(preview.finish()?);
    }
    Ok(output.into_boxed_slice())
}

fn preview_terraform(
    bytes: &[u8],
) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError> {
    preview_terraform_state(
        bytes,
        DeclaredConfigSource::Terraform,
        DeclaredConfigPreviewError::Terraform,
    )
}

fn preview_opentofu(
    bytes: &[u8],
) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError> {
    preview_terraform_state(
        bytes,
        DeclaredConfigSource::OpenTofu,
        DeclaredConfigPreviewError::OpenTofu,
    )
}

fn terraform_resource_parts(
    resource: &Value,
) -> Result<(&[Value], &str, TfMode), DeclaredConfigPreviewError> {
    let instances = resource
        .get("instances")
        .and_then(Value::as_array)
        .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
    let resource_type = resource
        .get("type")
        .and_then(Value::as_str)
        .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
    let mode = match resource.get("mode").and_then(Value::as_str) {
        Some("managed") => TfMode::Managed,
        Some("data") => TfMode::DataSource,
        _ => return Err(DeclaredConfigPreviewError::MalformedSource),
    };
    Ok((instances, resource_type, mode))
}

fn preview_terraform_state(
    bytes: &[u8],
    source: DeclaredConfigSource,
    source_error: fn(TfStateError) -> DeclaredConfigPreviewError,
) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError> {
    if bytes.len() > MAX_STATE_BYTES {
        return Err(source_error(TfStateError::MalformedState));
    }
    check_bytes(bytes)?;
    let decoded = decode::decode(bytes)?;
    let root = decoded.root();
    let resources = root
        .get("resources")
        .and_then(Value::as_array)
        .ok_or_else(|| source_error(TfStateError::MalformedState))?;
    let state = parse_tf_state(bytes).map_err(source_error)?;
    let mut cursor = TerraformPreviewCursor {
        validated: state.resources().iter(),
        indices: terraform::IndexBudget::new(&decoded),
        output: Vec::new(),
        source,
    };
    cursor
        .output
        .try_reserve_exact(
            state
                .resources()
                .iter()
                .filter(|resource| resource.deposed().is_none())
                .count(),
        )
        .map_err(|_| {
            DeclaredConfigPreviewError::Configuration(
                DeclaredConfigError::ConfigurationLimitExceeded,
            )
        })?;
    push_terraform_resources(&mut cursor, &decoded, resources)?;
    if cursor.validated.next().is_some() {
        return Err(DeclaredConfigPreviewError::MalformedSource);
    }
    Ok(cursor.output.into_boxed_slice())
}

fn push_terraform_resources(
    cursor: &mut TerraformPreviewCursor<'_, '_>,
    decoded: &Decoded,
    resources: &[Value],
) -> Result<(), DeclaredConfigPreviewError> {
    for resource in resources {
        let (instances, resource_type, mode) = terraform_resource_parts(resource)?;
        for instance in instances {
            push_terraform_instance(cursor, decoded, instance, resource_type, mode)?;
        }
    }
    Ok(())
}

struct TerraformPreviewCursor<'state, 'bytes> {
    validated: std::slice::Iter<'state, TfResource>,
    indices: terraform::IndexBudget<'bytes>,
    output: Vec<DeclaredConfigPreview>,
    source: DeclaredConfigSource,
}

fn push_terraform_instance(
    cursor: &mut TerraformPreviewCursor<'_, '_>,
    decoded: &Decoded,
    instance: &Value,
    resource_type: &str,
    mode: TfMode,
) -> Result<(), DeclaredConfigPreviewError> {
    let parsed = cursor
        .validated
        .next()
        .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
    if !terraform::matches_state_instance(decoded, instance, resource_type, mode, parsed) {
        return Err(DeclaredConfigPreviewError::MalformedSource);
    }
    if parsed.deposed().is_some() {
        cursor
            .indices
            .charge_deposed(instance.get("sensitive_attributes"))?;
        return Ok(());
    }
    let inner_instance = instance
        .as_object()
        .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
    let configuration = terraform::normalize_configuration(
        &mut cursor.indices,
        cursor.source,
        resource_type,
        terraform_attributes(inner_instance)?,
        inner_instance.get("sensitive_attributes"),
    )?;
    cursor.output.push(DeclaredConfigPreview {
        declaration_id: parsed.address().to_owned(),
        physical_id: inner_instance
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_owned),
        deployable: matches!(mode, TfMode::Managed),
        configuration,
        source: cursor.source,
    });
    Ok(())
}

fn terraform_attributes(
    instance: &Map<String, Value>,
) -> Result<&Map<String, Value>, DeclaredConfigPreviewError> {
    instance
        .get("attributes")
        .and_then(Value::as_object)
        .ok_or(DeclaredConfigPreviewError::MalformedSource)
}

fn decode_pulumi_preview(bytes: &[u8]) -> Result<Decoded, DeclaredConfigPreviewError> {
    if bytes.len() > MAX_EXPORT_BYTES {
        return Err(DeclaredConfigPreviewError::Pulumi(
            PulumiError::ExportTooLarge,
        ));
    }
    check_bytes(bytes)?;
    let decoded = decode::decode(bytes).map_err(|error| match error {
        DecodeError::DuplicateField => {
            DeclaredConfigPreviewError::Pulumi(PulumiError::DuplicateField)
        }
        other @ (DecodeError::InputLimitExceeded | DecodeError::Malformed) => other.into(),
    })?;
    Ok(decoded)
}

fn preview_pulumi(
    bytes: &[u8],
) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError> {
    let decoded = decode_pulumi_preview(bytes)?;
    let root = decoded.root();
    let export = parse_pulumi_export_value(root).map_err(DeclaredConfigPreviewError::Pulumi)?;
    let Some(deployment) = root.get("deployment").and_then(Value::as_object) else {
        return if export.resources().is_empty() {
            Ok(Vec::new().into_boxed_slice())
        } else {
            Err(DeclaredConfigPreviewError::MalformedSource)
        };
    };
    let resources = match deployment.get("resources") {
        Some(Value::Array(resources)) => resources,
        None if export.resources().is_empty() => return Ok(Vec::new().into_boxed_slice()),
        _ => return Err(DeclaredConfigPreviewError::MalformedSource),
    };
    let mut output = crate::try_vec_exact(
        export.resources().len(),
        DeclaredConfigError::ConfigurationLimitExceeded,
    )?;
    let decode_budget = PulumiDecodeBudget {
        root,
        remaining_nodes: Cell::new(None),
    };
    let live = resources
        .iter()
        .filter(|row| row.get("delete").and_then(Value::as_bool) != Some(true));
    let mut inner_live = live;
    for (urn, resource_type) in export.into_declarations() {
        let Some(row) = inner_live.next() else {
            return Err(DeclaredConfigPreviewError::MalformedSource);
        };
        if row.get("urn").and_then(Value::as_str) != Some(&urn) {
            return Err(DeclaredConfigPreviewError::MalformedSource);
        }
        let source = if matches!(row.get("custom"), Some(Value::Bool(false))) {
            DeclaredConfigSource::PulumiComponent
        } else {
            DeclaredConfigSource::PulumiCustom
        };
        let properties = property_map(row, "inputs")?;
        let configuration = normalize_properties(
            &decoded,
            (source, resource_type),
            properties,
            Encoding::Pulumi(&decode_budget),
            ConfigBudget::new(&decoded, properties)?,
        )?;
        output.push(DeclaredConfigPreview {
            declaration_id: urn,
            physical_id: row.get("id").and_then(Value::as_str).map(str::to_owned),
            deployable: true,
            configuration,
            source,
        });
    }
    if inner_live.next().is_some() {
        return Err(DeclaredConfigPreviewError::MalformedSource);
    }
    Ok(output.into_boxed_slice())
}

fn empty_properties() -> &'static Map<String, Value> {
    static EMPTY: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
    EMPTY.get_or_init(Map::new)
}

fn property_map<'a>(
    row: &'a Value,
    key: &str,
) -> Result<&'a Map<String, Value>, DeclaredConfigPreviewError> {
    match row.get(key) {
        None => Ok(empty_properties()),
        Some(Value::Object(properties)) => Ok(properties),
        Some(_) => Err(DeclaredConfigPreviewError::MalformedSource),
    }
}

fn normalize_properties<'a>(
    decoded: &Decoded,
    resource: (DeclaredConfigSource, impl Into<Cow<'a, str>>),
    properties: &Map<String, Value>,
    encoding: Encoding<'_>,
    mut budget: ConfigBudget,
) -> Result<DeclaredConfiguration, DeclaredConfigPreviewError> {
    let (source, resource_type) = resource;
    let mut raw = BTreeMap::new();
    for (key, value) in properties {
        let inner_value = convert_value(decoded, value, encoding, 0, &mut budget)
            .map_err(|_| DeclaredConfigError::ConfigurationLimitExceeded)?;
        raw.insert(key.clone(), inner_value);
    }
    normalize_declared_configuration_for_source(source, resource_type, raw)
        .map_err(DeclaredConfigPreviewError::Configuration)
}

fn convert_value(
    decoded: &Decoded,
    value: &Value,
    encoding: Encoding<'_>,
    depth: usize,
    budget: &mut ConfigBudget,
) -> Result<RawValue, UnknownReason> {
    if depth >= MAX_PREVIEW_DEPTH {
        budget.include_node(0)?;
        return Ok(RawValue::unresolved_expression(
            UnknownReason::NestingLimitExceeded,
        ));
    }
    match value {
        Value::Object(values) => {
            if let Encoding::Pulumi(decode_budget) = encoding
                && let Some(signature) = values.get(PULUMI_SIGNATURE_KEY)
            {
                return convert_pulumi_envelope(
                    decoded,
                    (values, signature),
                    decode_budget,
                    depth,
                    budget,
                );
            }
            convert_object(decoded, values, encoding, depth, budget)
        }
        Value::Null => {
            budget.include_node(0)?;
            Ok(RawValue::null())
        }
        Value::Bool(bool_value) => {
            budget.include_node(0)?;
            Ok(RawValue::boolean(*bool_value))
        }
        Value::Number(_) if decoded.is_unsupported_number(value) => {
            budget.include_node(0)?;
            Ok(RawValue::unresolved_expression(
                UnknownReason::UnsupportedExpression,
            ))
        }
        Value::Number(number) => {
            let token_bytes = decoded
                .number_token_bytes(value)
                .ok_or(UnknownReason::ValueLimitExceeded)?;
            budget.include_node(token_bytes)?;
            Ok(RawValue::leaf(
                RawValueKind::Scalar(DeclaredValue::Number(number.clone())),
                token_bytes,
            ))
        }
        Value::String(string_value) => convert_string(string_value, encoding, budget),
        Value::Array(values) => convert_array(decoded, values, encoding, depth, budget),
    }
}

fn convert_string(
    value: &str,
    encoding: Encoding<'_>,
    budget: &mut ConfigBudget,
) -> Result<RawValue, UnknownReason> {
    budget.include_node(value.len())?;
    Ok(match encoding {
        Encoding::CloudFormation => RawValue::from_cloudformation_literal(value.to_owned()),
        Encoding::Pulumi(_) if value == PULUMI_COMPUTED_PLACEHOLDER => {
            RawValue::unresolved_expression(UnknownReason::UnsupportedExpression)
        }
        Encoding::Pulumi(_) => RawValue::string(value.to_owned()),
    })
}

enum ValueByteWork<'a> {
    Node(&'a Value),
    ObjectKey(usize),
}

fn remaining_value_bytes(decoded: &Decoded, value: &Value, remaining: usize) -> Option<usize> {
    let mut resolved = remaining;
    let mut pending = vec![ValueByteWork::Node(value)];
    while let Some(work) = pending.pop() {
        resolved = remaining_value_byte_step(decoded, &mut pending, work, resolved)?;
    }
    Some(resolved)
}

fn remaining_value_byte_step<'a>(
    decoded: &Decoded,
    pending: &mut Vec<ValueByteWork<'a>>,
    work: ValueByteWork<'a>,
    remaining: usize,
) -> Option<usize> {
    match work {
        ValueByteWork::ObjectKey(key_bytes) => remaining.checked_sub(key_bytes),
        ValueByteWork::Node(value) => remaining_value_byte_node(decoded, pending, value, remaining),
    }
}

fn remaining_value_byte_node<'a>(
    decoded: &Decoded,
    pending: &mut Vec<ValueByteWork<'a>>,
    value: &'a Value,
    remaining: usize,
) -> Option<usize> {
    match value {
        Value::Null | Value::Bool(_) => Some(remaining),
        Value::Number(_) => remaining.checked_sub(decoded.number_token_bytes(value)?),
        Value::String(text) => remaining.checked_sub(text.len()),
        Value::Array(values) => {
            for matched_value in values.iter().rev() {
                pending.push(ValueByteWork::Node(matched_value));
            }
            Some(remaining)
        }
        Value::Object(values) => {
            for (key, item_value) in values.iter().rev() {
                pending.push(ValueByteWork::Node(item_value));
                pending.push(ValueByteWork::ObjectKey(key.len()));
            }
            Some(remaining)
        }
    }
}

fn convert_array(
    decoded: &Decoded,
    values: &[Value],
    encoding: Encoding<'_>,
    depth: usize,
    budget: &mut ConfigBudget,
) -> Result<RawValue, UnknownReason> {
    budget.include_node(0)?;
    if values.len() > MAX_PREVIEW_NODES.saturating_sub(budget.nodes) {
        return Err(UnknownReason::ValueLimitExceeded);
    }
    let mut items = crate::try_vec_exact(values.len(), UnknownReason::ValueLimitExceeded)?;
    for value in values {
        items.push(convert_value(
            decoded,
            value,
            encoding,
            depth.saturating_add(1),
            budget,
        )?);
    }
    Ok(RawValue::array(items.into_boxed_slice()))
}

fn convert_object(
    decoded: &Decoded,
    values: &Map<String, Value>,
    encoding: Encoding<'_>,
    depth: usize,
    budget: &mut ConfigBudget,
) -> Result<RawValue, UnknownReason> {
    if let Some(reason) = encoded_unknown(values, encoding) {
        budget.include_node(0)?;
        return Ok(RawValue::unresolved_expression(reason));
    }
    budget.include_node(0)?;
    if values.len() > MAX_PREVIEW_NODES.saturating_sub(budget.nodes) {
        return Err(UnknownReason::ValueLimitExceeded);
    }
    let mut object = BTreeMap::new();
    for (key, value) in values {
        budget.bytes = budget
            .bytes
            .checked_add(key.len())
            .filter(|bytes| *bytes <= MAX_PREVIEW_VALUE_BYTES)
            .ok_or(UnknownReason::ValueLimitExceeded)?;
        let resolved_value =
            convert_value(decoded, value, encoding, depth.saturating_add(1), budget)?;
        object.insert(key.clone(), resolved_value);
    }
    Ok(RawValue::object(object))
}

fn encoded_unknown(values: &Map<String, Value>, encoding: Encoding<'_>) -> Option<UnknownReason> {
    (matches!(encoding, Encoding::CloudFormation) && has_cloudformation_intrinsic_key(values))
        .then_some(UnknownReason::UnsupportedExpression)
}

fn convert_pulumi_envelope(
    decoded: &Decoded,
    envelope: (&Map<String, Value>, &Value),
    decode_budget: &PulumiDecodeBudget<'_>,
    depth: usize,
    budget: &mut ConfigBudget,
) -> Result<RawValue, UnknownReason> {
    let (values, signature) = envelope;
    budget.include_node(0)?;
    let inner_depth = depth.saturating_add(1);
    match pulumi_envelope(signature, values) {
        Some(PulumiEnvelope::Plaintext(text)) => {
            let state = inspect_pulumi_plaintext(text, decode_budget, inner_depth, budget)?;
            Ok(match state {
                PlaintextEvidence::Null => RawValue::sensitive(Box::new(RawValue::null())),
                PlaintextEvidence::NonNull => {
                    RawValue::leaf(RawValueKind::Scalar(DeclaredValue::Sensitive), 0)
                }
                PlaintextEvidence::Unknown(reason) => RawValue::unresolved_expression(reason),
            })
        }
        Some(PulumiEnvelope::Output { value, sensitive }) => {
            let raw = convert_value(
                decoded,
                value,
                Encoding::Pulumi(decode_budget),
                inner_depth,
                budget,
            )?;
            Ok(if sensitive {
                RawValue::sensitive(Box::new(raw))
            } else {
                raw
            })
        }
        None => Ok(RawValue::unresolved_expression(
            UnknownReason::UnsupportedExpression,
        )),
    }
}

enum PulumiEnvelope<'a> {
    Plaintext(&'a str),
    Output { value: &'a Value, sensitive: bool },
}

fn pulumi_envelope<'a>(
    signature: &Value,
    values: &'a Map<String, Value>,
) -> Option<PulumiEnvelope<'a>> {
    match signature.as_str()? {
        PULUMI_CHECKPOINT_SECRET if values.len() == 2 => values
            .get("plaintext")?
            .as_str()
            .map(PulumiEnvelope::Plaintext),
        PULUMI_OUTPUT_SIGNATURE => pulumi_output_payload(values),
        _ => None,
    }
}

fn pulumi_output_payload(values: &Map<String, Value>) -> Option<PulumiEnvelope<'_>> {
    let valid_field = |key: &String| {
        matches!(
            key.as_str(),
            PULUMI_SIGNATURE_KEY | "value" | "known" | "secret" | "dependencies"
        )
    };
    if !values.keys().all(valid_field)
        || !matches!(values.get("known"), None | Some(Value::Bool(true)))
    {
        return None;
    }
    if let Some(dependencies) = values.get("dependencies")
        && !dependencies.as_array()?.iter().all(Value::is_string)
    {
        return None;
    }
    let sensitive = match values.get("secret") {
        None => false,
        Some(Value::Bool(secret)) => *secret,
        Some(_) => return None,
    };
    Some(PulumiEnvelope::Output {
        value: values.get("value")?,
        sensitive,
    })
}

enum PlaintextEvidence {
    Null,
    NonNull,
    Unknown(UnknownReason),
}

fn inspect_pulumi_plaintext(
    text: &str,
    decode_budget: &PulumiDecodeBudget<'_>,
    depth: usize,
    budget: &mut ConfigBudget,
) -> Result<PlaintextEvidence, UnknownReason> {
    if depth >= MAX_PREVIEW_DEPTH {
        return Ok(PlaintextEvidence::Unknown(
            UnknownReason::NestingLimitExceeded,
        ));
    }
    match decode_budget.charge_plaintext_nodes(text, depth, budget) {
        Ok(()) => {}
        Err(UnknownReason::ValueLimitExceeded) => return Err(UnknownReason::ValueLimitExceeded),
        Err(reason) => return Ok(PlaintextEvidence::Unknown(reason)),
    }
    let decoded = match decode::decode(text.as_bytes()) {
        Ok(decoded) => decoded,
        Err(DecodeError::InputLimitExceeded) => return Err(UnknownReason::ValueLimitExceeded),
        Err(DecodeError::Malformed | DecodeError::DuplicateField) => {
            return Ok(PlaintextEvidence::Unknown(
                UnknownReason::UnsupportedExpression,
            ));
        }
    };
    inspect_plaintext_value(&decoded, decoded.root(), decode_budget, depth, budget)
}

enum PlaintextChildren<'a> {
    Array(std::slice::Iter<'a, Value>),
    Object(serde_json::map::Values<'a>),
}

impl<'a> Iterator for PlaintextChildren<'a> {
    type Item = &'a Value;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Array(values) => values.next(),
            Self::Object(values) => values.next(),
        }
    }
}

enum PlaintextWork<'a> {
    Node(&'a Value, usize),
    Fold {
        children: PlaintextChildren<'a>,
        evidence: PlaintextEvidence,
        child_depth: usize,
    },
}

struct PlaintextContext<'a, 'b, 'c, 'd> {
    decoded: &'a Decoded,
    decode_budget: &'b PulumiDecodeBudget<'c>,
    budget: &'d mut ConfigBudget,
}

fn combine_plaintext_evidence(
    evidence: PlaintextEvidence,
    child: PlaintextEvidence,
) -> PlaintextEvidence {
    use PlaintextEvidence::{NonNull, Unknown};
    match child {
        child @ Unknown(UnknownReason::NestingLimitExceeded) => child,
        child @ Unknown(_) if matches!(evidence, NonNull) => child,
        PlaintextEvidence::Null | NonNull | Unknown(_) => evidence,
    }
}

fn inspect_plaintext_value(
    decoded: &Decoded,
    value: &Value,
    decode_budget: &PulumiDecodeBudget<'_>,
    depth: usize,
    budget: &mut ConfigBudget,
) -> Result<PlaintextEvidence, UnknownReason> {
    let mut context = PlaintextContext {
        decoded,
        decode_budget,
        budget,
    };
    let mut pending = vec![PlaintextWork::Node(value, depth)];
    let mut evidence = PlaintextEvidence::NonNull;
    while let Some(work) = pending.pop() {
        evidence = inspect_plaintext_work(&mut pending, &mut context, work, evidence)?;
    }
    Ok(evidence)
}

fn inspect_plaintext_work<'a>(
    pending: &mut Vec<PlaintextWork<'a>>,
    context: &mut PlaintextContext<'_, '_, '_, '_>,
    work: PlaintextWork<'a>,
    evidence: PlaintextEvidence,
) -> Result<PlaintextEvidence, UnknownReason> {
    match work {
        PlaintextWork::Node(current, current_depth) => {
            match inspect_plaintext_node(pending, context, current, current_depth)? {
                Some(completed) => Ok(completed),
                None => Ok(evidence),
            }
        }
        PlaintextWork::Fold {
            mut children,
            evidence: accumulated,
            child_depth,
        } => {
            let combined = combine_plaintext_evidence(accumulated, evidence);
            if let Some(child) = children.next() {
                pending.push(PlaintextWork::Fold {
                    children,
                    evidence: combined,
                    child_depth,
                });
                pending.push(PlaintextWork::Node(child, child_depth));
                Ok(PlaintextEvidence::NonNull)
            } else {
                Ok(combined)
            }
        }
    }
}

fn inspect_plaintext_node<'a>(
    pending: &mut Vec<PlaintextWork<'a>>,
    context: &mut PlaintextContext<'_, '_, '_, '_>,
    value: &'a Value,
    depth: usize,
) -> Result<Option<PlaintextEvidence>, UnknownReason> {
    use PlaintextEvidence::{NonNull, Null, Unknown};
    if depth >= MAX_PREVIEW_DEPTH {
        return Ok(Some(Unknown(UnknownReason::NestingLimitExceeded)));
    }
    let child_depth = depth.saturating_add(1);
    let leaf = match value {
        Value::Null => Null,
        Value::Number(_) if context.decoded.is_unsupported_number(value) => {
            Unknown(UnknownReason::UnsupportedExpression)
        }
        Value::String(text) if text == PULUMI_COMPUTED_PLACEHOLDER => {
            Unknown(UnknownReason::UnsupportedExpression)
        }
        Value::Array(values) => {
            return Ok(inspect_plaintext_children(
                pending,
                PlaintextChildren::Array(values.iter()),
                child_depth,
            ));
        }
        Value::Object(values) => match values.get(PULUMI_SIGNATURE_KEY) {
            None => {
                return Ok(inspect_plaintext_children(
                    pending,
                    PlaintextChildren::Object(values.values()),
                    child_depth,
                ));
            }
            Some(signature) => {
                return inspect_signed_plaintext_object(
                    pending,
                    context,
                    pulumi_envelope(signature, values),
                    child_depth,
                );
            }
        },
        Value::Bool(_) | Value::Number(_) | Value::String(_) => NonNull,
    };
    Ok(Some(leaf))
}

fn inspect_plaintext_children<'a>(
    pending: &mut Vec<PlaintextWork<'a>>,
    mut children: PlaintextChildren<'a>,
    child_depth: usize,
) -> Option<PlaintextEvidence> {
    match children.next() {
        Some(first) => {
            pending.push(PlaintextWork::Fold {
                children,
                evidence: PlaintextEvidence::NonNull,
                child_depth,
            });
            pending.push(PlaintextWork::Node(first, child_depth));
            None
        }
        None => Some(PlaintextEvidence::NonNull),
    }
}

fn inspect_signed_plaintext_object<'a>(
    pending: &mut Vec<PlaintextWork<'a>>,
    context: &mut PlaintextContext<'_, '_, '_, '_>,
    envelope: Option<PulumiEnvelope<'a>>,
    child_depth: usize,
) -> Result<Option<PlaintextEvidence>, UnknownReason> {
    use PlaintextEvidence::Unknown;
    match envelope {
        Some(PulumiEnvelope::Plaintext(text)) => {
            context.budget.remaining_nested_plaintext_bytes = context
                .budget
                .remaining_nested_plaintext_bytes
                .checked_sub(text.len())
                .ok_or(UnknownReason::ValueLimitExceeded)?;
            let evidence =
                inspect_pulumi_plaintext(text, context.decode_budget, child_depth, context.budget)?;
            Ok(Some(evidence))
        }
        Some(PulumiEnvelope::Output {
            value: present_value,
            ..
        }) => {
            pending.push(PlaintextWork::Node(present_value, child_depth));
            Ok(None)
        }
        None => Ok(Some(Unknown(UnknownReason::UnsupportedExpression))),
    }
}

fn remaining_pulumi_document_nodes(value: &Value, remaining: usize) -> Option<usize> {
    let mut resolved = remaining;
    let mut pending = vec![value];
    while let Some(current) = pending.pop() {
        resolved = remaining_pulumi_document_node(&mut pending, current, resolved)?;
    }
    Some(resolved)
}

fn remaining_pulumi_document_node<'a>(
    pending: &mut Vec<&'a Value>,
    value: &'a Value,
    remaining: usize,
) -> Option<usize> {
    let resolved_remaining = remaining.checked_sub(1)?;
    match value {
        Value::Array(values) => {
            for matched_value in values.iter().rev() {
                pending.push(matched_value);
            }
        }
        Value::Object(values) => {
            for matched_value in values.values().rev() {
                pending.push(matched_value);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    Some(resolved_remaining)
}

#[derive(Clone, Copy)]
enum PlaintextContainer {
    Array,
    Object,
}

impl PlaintextContainer {
    fn boundary(self) -> (&'static [u8], PlaintextStep) {
        match self {
            Self::Array => (b"]", PlaintextStep::Value),
            Self::Object => (b"}", PlaintextStep::Key),
        }
    }
}

#[derive(Clone, Copy)]
enum PlaintextStep {
    Value,
    Key,
    FirstChild,
    AfterValue,
}

fn preflight_plaintext(
    text: &str,
    root_depth: usize,
    remaining: &mut usize,
) -> Result<(), UnknownReason> {
    let mut cutoff = false;
    match scan_plaintext(text.as_bytes(), root_depth, remaining, &mut cutoff) {
        Ok(()) | Err(UnknownReason::UnsupportedExpression) if cutoff => {
            Err(UnknownReason::NestingLimitExceeded)
        }
        result => result,
    }
}

struct PlaintextScan<'input, 'remaining, 'cutoff> {
    input: &'input [u8],
    frames: [PlaintextContainer; MAX_PREVIEW_DEPTH],
    depth: usize,
    root_depth: usize,
    step: PlaintextStep,
    remaining: &'remaining mut usize,
    cutoff: &'cutoff mut bool,
}

impl PlaintextScan<'_, '_, '_> {
    fn run(&mut self) -> Result<(), UnknownReason> {
        use UnknownReason::UnsupportedExpression;
        for _ in 0..=self.input.len().saturating_mul(2) {
            if self.advance()? {
                return Ok(());
            }
        }
        Err(UnsupportedExpression)
    }

    fn advance(&mut self) -> Result<bool, UnknownReason> {
        use UnknownReason::UnsupportedExpression;
        self.input = skip_plaintext_whitespace(self.input);
        self.step = match self.step {
            PlaintextStep::Value => self.value_step()?,
            PlaintextStep::Key => self.key_step()?,
            PlaintextStep::AfterValue if self.depth == self.root_depth => {
                return self
                    .input
                    .is_empty()
                    .then_some(true)
                    .ok_or(UnsupportedExpression);
            }
            PlaintextStep::FirstChild | PlaintextStep::AfterValue => self.boundary_step()?,
        };
        Ok(false)
    }

    fn value_step(&mut self) -> Result<PlaintextStep, UnknownReason> {
        let (rest, container) = scan_plaintext_value(self.input)?;
        self.input = rest;
        if self.depth >= MAX_PREVIEW_DEPTH {
            *self.cutoff = true;
            self.input = skip_cutoff_value(self.input, container)?;
            return Ok(PlaintextStep::AfterValue);
        }
        let (next_depth, next_step) = scan_open_value(
            &mut *self.remaining,
            &mut self.frames,
            self.depth,
            container,
        )?;
        self.depth = next_depth;
        Ok(next_step)
    }

    fn key_step(&mut self) -> Result<PlaintextStep, UnknownReason> {
        use UnknownReason::UnsupportedExpression;
        self.input = skip_plaintext_whitespace(skip_plaintext_string(self.input)?)
            .strip_prefix(b":")
            .ok_or(UnsupportedExpression)?;
        Ok(PlaintextStep::Value)
    }

    fn boundary_step(&mut self) -> Result<PlaintextStep, UnknownReason> {
        let (depth, input, step) =
            plaintext_boundary(&self.frames, self.depth, self.step, self.input)?;
        self.depth = depth;
        self.input = input;
        Ok(step)
    }
}

fn plaintext_boundary<'a>(
    frames: &[PlaintextContainer; MAX_PREVIEW_DEPTH],
    depth: usize,
    step: PlaintextStep,
    input: &'a [u8],
) -> Result<(usize, &'a [u8], PlaintextStep), UnknownReason> {
    use UnknownReason::{NestingLimitExceeded, UnsupportedExpression};
    let parent = depth.checked_sub(1).ok_or(UnsupportedExpression)?;
    let (closing, child) = frames.get(parent).ok_or(NestingLimitExceeded)?.boundary();
    if let Some(rest) = input.strip_prefix(closing) {
        return Ok((parent, rest, PlaintextStep::AfterValue));
    }
    if matches!(step, PlaintextStep::AfterValue) {
        let rest = input.strip_prefix(b",").ok_or(UnsupportedExpression)?;
        return Ok((depth, rest, child));
    }
    Ok((depth, input, child))
}

fn scan_plaintext(
    input: &[u8],
    root_depth: usize,
    remaining: &mut usize,
    cutoff: &mut bool,
) -> Result<(), UnknownReason> {
    let mut scan = PlaintextScan {
        input,
        frames: [PlaintextContainer::Array; MAX_PREVIEW_DEPTH],
        depth: root_depth,
        root_depth,
        step: PlaintextStep::Value,
        remaining,
        cutoff,
    };
    scan.run()
}

fn scan_open_value(
    remaining: &mut usize,
    frames: &mut [PlaintextContainer; MAX_PREVIEW_DEPTH],
    depth: usize,
    container: Option<PlaintextContainer>,
) -> Result<(usize, PlaintextStep), UnknownReason> {
    use UnknownReason::{NestingLimitExceeded, ValueLimitExceeded};
    *remaining = remaining.checked_sub(1).ok_or(ValueLimitExceeded)?;
    if let Some(present_container) = container {
        *frames.get_mut(depth).ok_or(NestingLimitExceeded)? = present_container;
        return Ok((depth.saturating_add(1), PlaintextStep::FirstChild));
    }
    Ok((depth, PlaintextStep::AfterValue))
}

fn skip_cutoff_value(
    input: &[u8],
    container: Option<PlaintextContainer>,
) -> Result<&[u8], UnknownReason> {
    match container {
        Some(_) => skip_cutoff_container(input),
        None => Ok(input),
    }
}

enum CutoffContainerStep<'a> {
    Continue(&'a [u8], usize),
    Done(&'a [u8]),
}

fn skip_cutoff_container(mut input: &[u8]) -> Result<&[u8], UnknownReason> {
    let mut open = 1usize;
    while let [byte, rest @ ..] = input {
        match cutoff_container_step(input, *byte, rest, open)? {
            CutoffContainerStep::Continue(remaining, next_open) => {
                input = remaining;
                open = next_open;
            }
            CutoffContainerStep::Done(finished) => return Ok(finished),
        }
    }
    Err(UnknownReason::UnsupportedExpression)
}

fn cutoff_container_step<'a>(
    input: &'a [u8],
    byte: u8,
    rest: &'a [u8],
    open: usize,
) -> Result<CutoffContainerStep<'a>, UnknownReason> {
    let next_open = match byte {
        b'"' => {
            return Ok(CutoffContainerStep::Continue(
                skip_plaintext_string(input)?,
                open,
            ));
        }
        b'[' | b'{' => open
            .checked_add(1)
            .ok_or(UnknownReason::ValueLimitExceeded)?,
        b']' | b'}' => {
            let closed = open.saturating_sub(1);
            if closed == 0 {
                return Ok(CutoffContainerStep::Done(rest));
            }
            closed
        }
        _ => open,
    };
    Ok(CutoffContainerStep::Continue(rest, next_open))
}

fn scan_plaintext_value(
    input: &[u8],
) -> Result<(&[u8], Option<PlaintextContainer>), UnknownReason> {
    use UnknownReason::UnsupportedExpression;
    Ok(match input {
        [b'[', rest @ ..] => (rest, Some(PlaintextContainer::Array)),
        [b'{', rest @ ..] => (rest, Some(PlaintextContainer::Object)),
        [b'"', ..] => (skip_plaintext_string(input)?, None),
        [b't', ..] => (
            input.strip_prefix(b"true").ok_or(UnsupportedExpression)?,
            None,
        ),
        [b'f', ..] => (
            input.strip_prefix(b"false").ok_or(UnsupportedExpression)?,
            None,
        ),
        [b'n', ..] => (
            input.strip_prefix(b"null").ok_or(UnsupportedExpression)?,
            None,
        ),
        [b'-' | b'0'..=b'9', ..] => (skip_plaintext_number(input)?, None),
        _ => return Err(UnsupportedExpression),
    })
}

fn skip_plaintext_whitespace(mut input: &[u8]) -> &[u8] {
    while let [b' ' | b'\t' | b'\r' | b'\n', rest @ ..] = input {
        input = rest;
    }
    input
}

fn skip_plaintext_number(input: &[u8]) -> Result<&[u8], UnknownReason> {
    let inner_input = match input {
        [b'-', rest @ ..] => rest,
        _ => input,
    };
    let mut rest = match inner_input {
        [b'0', rest @ ..] => rest,
        _ => skip_plaintext_digits(inner_input)?,
    };
    if let [b'.', digits @ ..] = rest {
        rest = skip_plaintext_digits(digits)?;
    }
    if let [b'e' | b'E', exponent @ ..] = rest {
        let digits = match exponent {
            [b'+' | b'-', digits @ ..] => digits,
            _ => exponent,
        };
        rest = skip_plaintext_digits(digits)?;
    }
    Ok(rest)
}

fn skip_plaintext_digits(input: &[u8]) -> Result<&[u8], UnknownReason> {
    let mut rest = input;
    while let [b'0'..=b'9', tail @ ..] = rest {
        rest = tail;
    }
    (rest.len() < input.len())
        .then_some(rest)
        .ok_or(UnknownReason::UnsupportedExpression)
}

fn skip_plaintext_string(input: &[u8]) -> Result<&[u8], UnknownReason> {
    use UnknownReason::UnsupportedExpression;
    let mut tail = input.strip_prefix(b"\"").ok_or(UnsupportedExpression)?;
    while let [byte, rest @ ..] = tail {
        tail = match byte {
            b'"' => return Ok(rest),
            b'\\' => skip_plaintext_escape(rest)?,
            0..=0x1f => return Err(UnsupportedExpression),
            _ => rest,
        };
    }
    Err(UnsupportedExpression)
}

fn skip_plaintext_escape(input: &[u8]) -> Result<&[u8], UnknownReason> {
    use UnknownReason::UnsupportedExpression;
    match input {
        [
            b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't',
            rest @ ..,
        ] => Ok(rest),
        [b'u', hex @ ..] => hex
            .split_at_checked(4)
            .filter(|(digits, _)| digits.iter().all(u8::is_ascii_hexdigit))
            .map(|(_, rest)| rest)
            .ok_or(UnsupportedExpression),
        _ => Err(UnsupportedExpression),
    }
}

fn check_bytes(bytes: &[u8]) -> Result<(), DeclaredConfigPreviewError> {
    if bytes.len() > MAX_PREVIEW_BYTES {
        Err(DeclaredConfigPreviewError::InputLimitExceeded)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ArtifactFile, DeclaredConfigError, DeclaredConfigPreview, DeclaredConfigPreviewError,
        DeclaredConfigPreviewInput, MAX_PREVIEW_DEPTH, MAX_PREVIEW_NODES, MAX_PREVIEW_VALUE_BYTES,
        PULUMI_CHECKPOINT_SECRET, PULUMI_OUTPUT_SIGNATURE, PULUMI_SIGNATURE_KEY, UnknownReason,
        preview_declared_configurations,
    };
    use crate::iac::declared_config::{ConfiguredValue, DeclaredPropertyValue, DeclaredValue};
    use serde_json::{Map, Value, json};
    use std::collections::BTreeMap;

    const CDK_MANIFEST: &[u8] = br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"template.json"}}}}"#;
    const COMPUTED_UUID: &str = "04da6b54-80e4-46f7-96ec-b56ff0331ba9";

    fn cdk_path_template(keys: &[String], extra: Option<&str>) -> String {
        let properties = BTreeMap::from_iter(
            keys.iter()
                .map(String::as_str)
                .chain(extra)
                .map(|key| (key, true)),
        );
        json!({"Resources": {"Bucket": {"Type": "AWS::S3::Bucket", "Properties": properties}}})
            .to_string()
    }

    fn repeated_cdk_previews(
        stacks: usize,
        template: &str,
        last_template: &str,
    ) -> Result<Box<[DeclaredConfigPreview]>, DeclaredConfigPreviewError> {
        let artifacts = Map::from_iter((1..=stacks).map(|index| {
            let path = if index == stacks {
                "last.json"
            } else {
                "template.json"
            };
            (
                format!("Stack{index}"),
                json!({
                    "type": "aws:cloudformation:stack",
                    "properties": {"templateFile": path},
                }),
            )
        }));
        let manifest = json!({"artifacts": artifacts}).to_string();
        let files = [
            ArtifactFile {
                path: "template.json",
                bytes: template.as_bytes(),
            },
            ArtifactFile {
                path: "last.json",
                bytes: last_template.as_bytes(),
            },
        ];
        preview_declared_configurations(DeclaredConfigPreviewInput::Cdk {
            manifest: manifest.as_bytes(),
            files: &files,
        })
    }

    #[test]
    fn cdk_preview_shares_path_segment_and_key_byte_limits_across_stacks()
    -> Result<(), DeclaredConfigPreviewError> {
        let prefix = "a.".repeat(63);
        for (stacks, keys) in [
            (
                256,
                (0..16).map(|index| format!("{prefix}p{index}")).collect(),
            ),
            (512, vec!["a".repeat(4096), "b".repeat(4096)]),
        ] {
            let template = cdk_path_template(&keys, None);
            let previews = repeated_cdk_previews(stacks, &template, &template)?;
            assert_eq!(previews.len(), stacks);
            let last_id = format!("Stack{stacks}/Bucket");
            let last = previews
                .iter()
                .find(|preview| preview.declaration_id() == last_id)
                .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
            let key = keys
                .first()
                .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
            assert_eq!(
                last.configuration().property(key),
                Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))),
            );
            drop(previews);

            let one_over = cdk_path_template(&keys, Some("x"));
            assert_eq!(
                repeated_cdk_previews(stacks, &template, &one_over),
                Err(DeclaredConfigError::ConfigurationLimitExceeded.into()),
            );
        }
        Ok(())
    }

    #[test]
    fn cdk_preview_shares_projected_value_nodes_across_template_aliases()
    -> Result<(), DeclaredConfigPreviewError> {
        let template = |items, enabled| {
            let deep = (0..8).fold(json!([false, false]), |value, _| Value::Array(vec![value]));
            json!({"Resources": {"Bucket": {"Type": "AWS::S3::Bucket", "Properties": {
                "items": {"values": vec![Value::Null; items]},
                "deep": deep,
                "intrinsic": {"Ref": ["ignored", "subtree"]},
                "enabled": enabled,
            }}}})
            .to_string()
        };
        let exact = template(2_031, true);
        let previews = repeated_cdk_previews(32, &exact, &exact)?;
        assert_eq!(previews.len(), 32);
        let last = previews
            .last()
            .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
        assert_eq!(last.declaration_id(), "Stack32/Bucket");
        assert!(matches!(
            last.configuration().property("items"),
            Ok(DeclaredPropertyValue::Known(DeclaredValue::Object(object)))
                if matches!(object.get("values"), Some(ConfiguredValue::Known(DeclaredValue::Array(items)))
                    if items.len() == 2_031 && items.iter().all(|item| *item == ConfiguredValue::ExplicitNull))
        ));
        assert_eq!(
            last.configuration().property("enabled"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))),
        );
        drop(previews);

        assert_eq!(
            repeated_cdk_previews(32, &exact, &template(2_032, true)),
            Err(DeclaredConfigError::ConfigurationLimitExceeded.into()),
        );
        let recovered = repeated_cdk_previews(32, &exact, &template(2_031, false))?;
        let next_last = recovered
            .last()
            .ok_or(DeclaredConfigPreviewError::MalformedSource)?;
        assert_eq!(next_last.declaration_id(), "Stack32/Bucket");
        assert_eq!(
            next_last.configuration().property("enabled"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(false))),
        );
        Ok(())
    }

    fn pulumi_export_with_inputs(inputs: &str) -> String {
        format!(
            r#"{{"version":3,"deployment":{{"resources":[{{"urn":"urn:pulumi:dev::project::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","inputs":{inputs}}}]}}}}"#,
        )
    }

    fn pulumi_inputs_preview(
        inputs: &str,
    ) -> Result<DeclaredConfigPreview, DeclaredConfigPreviewError> {
        let export = pulumi_export_with_inputs(inputs);
        let previews =
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(export.as_bytes()))?;
        let [preview]: [DeclaredConfigPreview; 1] = previews
            .into_vec()
            .try_into()
            .map_err(|_| DeclaredConfigPreviewError::MalformedSource)?;
        Ok(preview)
    }

    fn checkpoint_secret(text: &str) -> Value {
        json!({(PULUMI_SIGNATURE_KEY): PULUMI_CHECKPOINT_SECRET, "plaintext": text})
    }

    #[test]
    fn pulumi_checkpoint_secrets_preserve_null_and_redact_only_valid_plaintext()
    -> Result<(), DeclaredConfigPreviewError> {
        let sensitive = DeclaredPropertyValue::Known(&DeclaredValue::Sensitive);
        let sensitive_null = DeclaredPropertyValue::Known(&DeclaredValue::SensitiveNull);
        let unknown = DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression);
        for (fields, expected) in [
            (r#", "plaintext":"null""#, &sensitive_null),
            (
                r#", "plaintext":"{\"key\":[\"sealed-preview\",null]}""#,
                &sensitive,
            ),
            (r#", "ciphertext":"null""#, &unknown),
            (r#", "ciphertext":"sealed-preview""#, &unknown),
            (r#", "ciphertext":"sealed-preview", "value":null"#, &unknown),
            (r#", "plaintext":"null", "ciphertext":"""#, &unknown),
            (r#", "plaintext":"null", "value":false"#, &unknown),
            (r#", "plaintext":"null", "extra":true"#, &unknown),
            (r#", "value":null"#, &unknown),
            (r#", "plaintext":null"#, &unknown),
            (r#", "ciphertext":false"#, &unknown),
            ("", &unknown),
            (r#", "plaintext":"""#, &unknown),
            (r#", "plaintext":"null false""#, &unknown),
            (r#", "plaintext":"{\"x\":true,\"x\":false}""#, &unknown),
            (r#", "plaintext":"[1e400]""#, &unknown),
            (r#", "plaintext":"0.1""#, &unknown),
            (
                r#", "plaintext":"\"04da6b54-80e4-46f7-96ec-b56ff0331ba9\"""#,
                &unknown,
            ),
            (r#", "plaintext":"0.125""#, &sensitive),
            (r#", "plaintext":"\"null\"""#, &sensitive),
            (r#", "plaintext":"null""#, &sensitive_null),
        ] {
            let inputs = format!(
                r#"{{"value":{{"{PULUMI_SIGNATURE_KEY}":"{PULUMI_CHECKPOINT_SECRET}"{fields}}},"enabled":true}}"#
            );
            let preview = pulumi_inputs_preview(&inputs)?;
            let configuration = preview.configuration();
            assert_eq!(
                configuration.property("value").as_ref(),
                Ok(expected),
                "{fields}"
            );
            assert_eq!(
                configuration.property("enabled"),
                Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
            );
            assert_eq!(
                configuration.property("omitted"),
                Ok(DeclaredPropertyValue::Absent)
            );
            assert!(!format!("{preview:?}").contains("sealed-preview"));
        }
        Ok(())
    }

    #[test]
    fn pulumi_checkpoint_plaintext_does_not_reset_depth_or_configuration_bytes()
    -> Result<(), DeclaredConfigPreviewError> {
        for (depth, expected) in [
            (
                MAX_PREVIEW_DEPTH.saturating_sub(2),
                DeclaredPropertyValue::Known(&DeclaredValue::Sensitive),
            ),
            (
                MAX_PREVIEW_DEPTH.saturating_sub(1),
                DeclaredPropertyValue::Unknown(&UnknownReason::NestingLimitExceeded),
            ),
        ] {
            let plaintext = format!("{}null{}", "[".repeat(depth), "]".repeat(depth));
            let inputs = json!({"value": checkpoint_secret(&plaintext)});
            let preview = pulumi_inputs_preview(&inputs.to_string())?;
            assert_eq!(preview.configuration().property("value"), Ok(expected));
        }
        let mut nested = String::from("null");
        for depth in 1..=MAX_PREVIEW_DEPTH {
            let envelope = checkpoint_secret(&nested);
            nested = envelope.to_string();
            let inputs = json!({"value": envelope}).to_string();
            let preview = pulumi_inputs_preview(&inputs)?;
            let expected = if depth < MAX_PREVIEW_DEPTH {
                DeclaredPropertyValue::Known(&DeclaredValue::SensitiveNull)
            } else {
                DeclaredPropertyValue::Unknown(&UnknownReason::NestingLimitExceeded)
            };
            assert_eq!(preview.configuration().property("value"), Ok(expected));
        }
        assert_eq!(
            pulumi_inputs_preview(
                &json!({"value": checkpoint_secret(&"[".repeat(128))}).to_string()
            )?
            .configuration()
            .property("value"),
            Ok(DeclaredPropertyValue::Unknown(
                &UnknownReason::NestingLimitExceeded
            )),
        );
        let overhead = "valueplaintext"
            .len()
            .saturating_add(PULUMI_SIGNATURE_KEY.len())
            .saturating_add(PULUMI_CHECKPOINT_SECRET.len())
            .saturating_add(2);
        let payload = "x".repeat(MAX_PREVIEW_VALUE_BYTES.saturating_sub(overhead));
        let exact = json!({"value": checkpoint_secret(&format!("\"{payload}\""))}).to_string();
        let over = json!({"value": checkpoint_secret(&format!("\"{payload}x\""))}).to_string();
        let accepted = pulumi_inputs_preview(&exact)?;
        assert_eq!(
            accepted.configuration().property("value"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Sensitive))
        );
        assert_eq!(
            pulumi_inputs_preview(&over),
            Err(DeclaredConfigError::ConfigurationLimitExceeded.into())
        );
        assert_eq!(pulumi_inputs_preview(&exact), Ok(accepted));
        Ok(())
    }

    #[test]
    fn pulumi_nested_plaintexts_share_the_configuration_decode_byte_budget()
    -> Result<(), DeclaredConfigPreviewError> {
        let overhead = "valueplaintext"
            .len()
            .saturating_add(PULUMI_SIGNATURE_KEY.len())
            .saturating_add(PULUMI_CHECKPOINT_SECRET.len())
            .saturating_add(checkpoint_secret("\"\"").to_string().len())
            .saturating_add(2);
        let payload_bytes = MAX_PREVIEW_VALUE_BYTES.saturating_sub(overhead) / 2;
        let payload = "x".repeat(payload_bytes);
        let mut outer_text = checkpoint_secret(&format!("\"{payload}\"")).to_string();
        let inputs = |text: &str| json!({"value": checkpoint_secret(text)}).to_string();
        let exact = inputs(outer_text.as_str());
        let accepted = pulumi_inputs_preview(&exact)?;
        assert_eq!(
            accepted.configuration().property("value"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Sensitive)),
        );
        outer_text.push(' ');
        assert_eq!(
            pulumi_inputs_preview(&inputs(outer_text.as_str())),
            Err(DeclaredConfigError::ConfigurationLimitExceeded.into()),
        );
        assert_eq!(outer_text.pop(), Some(' '));
        let with_sibling = json!({"value": checkpoint_secret(&outer_text), "x": true});
        assert_eq!(
            pulumi_inputs_preview(&with_sibling.to_string()),
            Err(DeclaredConfigError::ConfigurationLimitExceeded.into()),
        );
        assert_eq!(pulumi_inputs_preview(&exact), Ok(accepted));
        Ok(())
    }

    #[test]
    fn pulumi_checkpoint_plaintexts_share_the_document_node_budget_across_resources()
    -> Result<(), DeclaredConfigPreviewError> {
        let items = MAX_PREVIEW_NODES.saturating_sub(20) / 2;
        let resource = |name, next_items: usize| {
            let plaintext = format!("[{}0]", "0,".repeat(next_items.saturating_sub(1)));
            json!({
                "urn": format!("urn:pulumi:dev::project::aws:s3/bucket:Bucket::{name}"),
                "type": "aws:s3/bucket:Bucket",
                "inputs": {"secret": checkpoint_secret(&plaintext)},
            })
        };
        let preview = |second| {
            let export = json!({"version": 3, "deployment": {
                "resources": [resource("first", items), resource("second", second)],
            }})
            .to_string();
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(export.as_bytes()))
        };
        let accepted = preview(items)?;
        let [first, second] = accepted.as_ref() else {
            return Err(DeclaredConfigPreviewError::MalformedSource);
        };
        for (declaration, name) in [(first, "first"), (second, "second")] {
            assert_eq!(
                declaration.declaration_id(),
                format!("urn:pulumi:dev::project::aws:s3/bucket:Bucket::{name}"),
            );
            assert_eq!(
                declaration.configuration().property("secret"),
                Ok(DeclaredPropertyValue::Known(&DeclaredValue::Sensitive)),
            );
        }
        assert_eq!(
            preview(items.saturating_add(1)),
            Err(DeclaredConfigError::ConfigurationLimitExceeded.into()),
        );
        assert_eq!(preview(items), Ok(accepted));
        Ok(())
    }

    #[test]
    fn pulumi_plaintext_depth_cutoff_does_not_hide_document_quota_spill()
    -> Result<(), DeclaredConfigPreviewError> {
        let preview = |plaintext: &str, remaining: usize| {
            let filler = MAX_PREVIEW_NODES
                .saturating_sub(13)
                .saturating_sub(remaining);
            pulumi_inputs_preview(
                &json!({
                    "checkpoint": checkpoint_secret(plaintext),
                    "enabled": true,
                    "filler": vec![true; filler],
                })
                .to_string(),
            )
        };
        for deep in [
            "[[[[[[0]]]]]]",
            r#"[[[[[[{"quoted":"}]\"[","nested":[null]}]]]]]]"#,
        ] {
            let forward = format!(r#"{{"deep":{deep},"flat":0}}"#);
            let reverse = format!(r#"{{"flat":0,"deep":{deep}}}"#);
            let accepted = preview(forward.as_str(), 8)?;
            assert_eq!(
                accepted.configuration().property("checkpoint"),
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::NestingLimitExceeded
                )),
            );
            assert_eq!(
                accepted.configuration().property("enabled"),
                Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true))),
            );
            for plaintext in [forward.as_str(), reverse.as_str()] {
                assert_eq!(
                    preview(plaintext, 7),
                    Err(DeclaredConfigError::ConfigurationLimitExceeded.into()),
                );
            }
            assert_eq!(preview(reverse.as_str(), 8).as_ref(), Ok(&accepted));
            assert_eq!(preview(forward.as_str(), 8), Ok(accepted));
        }
        Ok(())
    }

    #[test]
    fn pulumi_output_payload_presence_preserves_known_null_and_secret_values()
    -> Result<(), DeclaredConfigPreviewError> {
        let known = DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true));
        let unknown = DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression);
        let sensitive = DeclaredPropertyValue::Known(&DeclaredValue::Sensitive);
        let sensitive_null = DeclaredPropertyValue::Known(&DeclaredValue::SensitiveNull);
        for (fields, expected) in [
            (r#", "value":true"#, &known),
            (r#", "value":null"#, &DeclaredPropertyValue::ExplicitNull),
            (r#", "value":true, "secret":true"#, &sensitive),
            (r#", "value":null, "secret":true"#, &sensitive_null),
            (r#", "value":true, "known":true, "secret":false"#, &known),
            ("", &unknown),
            (r#", "known":false"#, &unknown),
            (r#", "known":false, "value":true"#, &unknown),
            (r#", "known":true"#, &unknown),
            (r#", "known":"true", "value":true"#, &unknown),
            (r#", "secret":"false", "value":true"#, &unknown),
            (
                r#", "value":true, "dependencies":["urn:pulumi:dev::project::aws:s3/bucket:Bucket::dep"]"#,
                &known,
            ),
            (r#", "value":true, "dependencies":[false]"#, &unknown),
            (r#", "value":null, "dependencies":null"#, &unknown),
            (
                r#", "value":null, "secret":true, "dependencies":["dep", null]"#,
                &unknown,
            ),
            (
                r#", "value":null, "dependencies":[]"#,
                &DeclaredPropertyValue::ExplicitNull,
            ),
            (
                r#", "value":null, "secret":true, "dependencies":["dep"]"#,
                &sensitive_null,
            ),
            (
                r#", "value":null, "secret":true, "ciphertext":"opaque""#,
                &unknown,
            ),
            (r#", "value":null, "plaintext":"null""#, &unknown),
            (r#", "value":null, "extra":true"#, &unknown),
        ] {
            let inputs = format!(
                r#"{{"value":{{"{PULUMI_SIGNATURE_KEY}":"{PULUMI_OUTPUT_SIGNATURE}"{fields}}}}}"#,
            );
            let preview = pulumi_inputs_preview(&inputs)?;
            assert_eq!(
                preview.configuration().property("value").as_ref(),
                Ok(expected),
                "{fields}"
            );
            assert_eq!(
                preview.configuration().property("omitted"),
                Ok(DeclaredPropertyValue::Absent)
            );
        }
        Ok(())
    }

    #[test]
    fn pulumi_computed_placeholder_is_unknown_between_known_previews()
    -> Result<(), DeclaredConfigPreviewError> {
        let ready = DeclaredValue::String(String::from("ready"));
        let other_uuid = "04da6b54-80e4-46f7-96ec-b56ff0331ba8";
        let recovered = DeclaredValue::String(String::from(other_uuid));
        for (value, expected) in [
            ("ready", DeclaredPropertyValue::Known(&ready)),
            (
                COMPUTED_UUID,
                DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression),
            ),
            (other_uuid, DeclaredPropertyValue::Known(&recovered)),
        ] {
            let preview = pulumi_inputs_preview(&format!(r#"{{"value":"{value}"}}"#))?;
            assert_eq!(preview.configuration().property("value"), Ok(expected));
        }
        Ok(())
    }

    #[test]
    fn template_previews_reject_structural_intrinsics_and_preserve_ordinary_keys()
    -> Result<(), DeclaredConfigPreviewError> {
        let include = r#"{"Fn::Transform":{"Name":"AWS::Include","Parameters":{"Location":"s3://bucket/key"}}}"#;
        let properties = format!(
            r#"{{
            "value":"{COMPUTED_UUID}",
            "nested":{include},
            "mixedTransform":{{"Version":true,"Fn::Transform":{{"Name":"Macro"}}}},
            "mixedRef":[{{"Ref":"Target","literal":true}}],
            "mixedUnknown":{{"Fn::Future":null,"literal":false}},
            "ordinary":{{"Transform":true,"Reference":false,"Fn:Literal":null}}
        }}"#
        );
        let expected = DeclaredValue::String(String::from(COMPUTED_UUID));
        let ordinary = DeclaredValue::Object(BTreeMap::from([
            ("Fn:Literal".to_owned(), ConfiguredValue::ExplicitNull),
            (
                "Reference".to_owned(),
                ConfiguredValue::Known(DeclaredValue::Boolean(false)),
            ),
            (
                "Transform".to_owned(),
                ConfiguredValue::Known(DeclaredValue::Boolean(true)),
            ),
        ]));
        for (root, row, current_properties, valid) in [
            ("", "", properties.as_str(), true),
            (r#""Transform":"Macro","#, "", properties.as_str(), false),
            (r#""Transform":["Macro"],"#, "", properties.as_str(), false),
            (r#""Transform":null,"#, "", properties.as_str(), false),
            (
                r#""Fn::Transform":{"Name":"Macro"},"#,
                "",
                properties.as_str(),
                false,
            ),
            (
                "",
                r#""Fn::Transform":{"Name":"Macro"},"#,
                properties.as_str(),
                false,
            ),
            ("", "", include, false),
            ("", "", properties.as_str(), true),
        ] {
            let template = format!(
                r#"{{{root}"Resources":{{"Ref":{{{row}"Type":"AWS::S3::Bucket","Properties":{current_properties}}}}}}}"#,
            );
            let files = [ArtifactFile {
                path: "template.json",
                bytes: template.as_bytes(),
            }];
            for input in [
                DeclaredConfigPreviewInput::CloudFormation(template.as_bytes()),
                DeclaredConfigPreviewInput::Cdk {
                    manifest: CDK_MANIFEST,
                    files: &files,
                },
            ] {
                let result = preview_declared_configurations(input);
                if !valid {
                    assert_eq!(
                        result,
                        Err(DeclaredConfigPreviewError::MalformedSource),
                        "{template}"
                    );
                    continue;
                }
                let previews = result?;
                let [preview] = previews.as_ref() else {
                    return Err(DeclaredConfigPreviewError::MalformedSource);
                };
                let configuration = preview.configuration();
                assert_eq!(
                    configuration.property("value"),
                    Ok(DeclaredPropertyValue::Known(&expected))
                );
                assert_eq!(
                    configuration.property("ordinary"),
                    Ok(DeclaredPropertyValue::Known(&ordinary))
                );
                for key in ["nested", "mixedTransform", "mixedRef", "mixedUnknown"] {
                    assert_eq!(
                        configuration.property(key),
                        Ok(DeclaredPropertyValue::Unknown(
                            &UnknownReason::UnsupportedExpression
                        )),
                        "{key}"
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn preview_number_byte_limit_uses_lexeme_not_rendered_length()
    -> Result<(), DeclaredConfigPreviewError> {
        let pad = "x".repeat(16_372);
        let number = DeclaredValue::Number(
            serde_json::Number::from_f64(100.0)
                .ok_or(DeclaredConfigPreviewError::MalformedSource)?,
        );
        for (token, fits) in [("1e2", true), ("1e+2", false), ("1e2", true)] {
            let properties = format!(r#"{{"number":{token},"pad":"{pad}"}}"#);
            let template = format!(
                r#"{{"Resources":{{"Bucket":{{"Type":"AWS::S3::Bucket","Properties":{properties}}}}}}}"#,
            );
            let files = [ArtifactFile {
                path: "template.json",
                bytes: template.as_bytes(),
            }];
            let export = pulumi_export_with_inputs(&properties);
            for input in [
                DeclaredConfigPreviewInput::CloudFormation(template.as_bytes()),
                DeclaredConfigPreviewInput::Cdk {
                    manifest: CDK_MANIFEST,
                    files: &files,
                },
                DeclaredConfigPreviewInput::Pulumi(export.as_bytes()),
            ] {
                let result = preview_declared_configurations(input);
                if !fits {
                    assert_eq!(
                        result,
                        Err(DeclaredConfigError::ConfigurationLimitExceeded.into())
                    );
                    continue;
                }
                let previews = result?;
                let [preview] = previews.as_ref() else {
                    return Err(DeclaredConfigPreviewError::MalformedSource);
                };
                assert_eq!(
                    preview.configuration().property("number"),
                    Ok(DeclaredPropertyValue::Known(&number)),
                );
                assert!(matches!(
                    preview.configuration().property("pad"),
                    Ok(DeclaredPropertyValue::Known(DeclaredValue::String(text))) if text == &pad
                ));
            }
        }
        Ok(())
    }

    #[test]
    fn preview_budgets_strings_at_the_nesting_cutoff() -> Result<(), DeclaredConfigPreviewError> {
        for (payload_bytes, fits) in [(16_374, true), (16_375, false)] {
            let properties = format!(
                r#"{{"deep":[[[[[[[["{}"]]]]]]]],"ok":true,"null":null}}"#,
                "x".repeat(payload_bytes),
            );
            let template = format!(
                r#"{{"Resources":{{"Bucket":{{"Type":"AWS::S3::Bucket","Properties":{properties}}}}}}}"#,
            );
            let files = [ArtifactFile {
                path: "template.json",
                bytes: template.as_bytes(),
            }];
            let state = format!(
                r#"{{"version":4,"serial":7,"lineage":"L","resources":[{{"mode":"managed","type":"aws_s3_bucket","name":"bucket","provider":"hashicorp/aws","instances":[{{"id":"bucket-1","attributes":{properties},"sensitive_attributes":[[{{"type":"get_attr","value":"deep"}}]]}}]}}]}}"#,
            );
            let export = format!(
                r#"{{"version":3,"deployment":{{"resources":[{{"urn":"urn:pulumi:dev::project::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","inputs":{properties}}}]}}}}"#,
            );
            for (source, input) in [
                (
                    "CloudFormation",
                    DeclaredConfigPreviewInput::CloudFormation(template.as_bytes()),
                ),
                (
                    "CDK",
                    DeclaredConfigPreviewInput::Cdk {
                        manifest: CDK_MANIFEST,
                        files: &files,
                    },
                ),
                (
                    "Terraform",
                    DeclaredConfigPreviewInput::Terraform(state.as_bytes()),
                ),
                (
                    "OpenTofu",
                    DeclaredConfigPreviewInput::OpenTofu(state.as_bytes()),
                ),
                (
                    "Pulumi",
                    DeclaredConfigPreviewInput::Pulumi(export.as_bytes()),
                ),
            ] {
                let result = preview_declared_configurations(input);
                if !fits {
                    assert_eq!(
                        result,
                        Err(DeclaredConfigError::ConfigurationLimitExceeded.into()),
                        "{source}",
                    );
                    continue;
                }
                let previews = result?;
                let [preview] = previews.as_ref() else {
                    return Err(DeclaredConfigPreviewError::MalformedSource);
                };
                let configuration = preview.configuration();
                let state_only = matches!(
                    input,
                    DeclaredConfigPreviewInput::Terraform(_)
                        | DeclaredConfigPreviewInput::OpenTofu(_)
                );
                for (key, expected) in [
                    (
                        "deep",
                        DeclaredPropertyValue::Unknown(&UnknownReason::NestingLimitExceeded),
                    ),
                    (
                        "ok",
                        DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)),
                    ),
                    ("null", DeclaredPropertyValue::ExplicitNull),
                    ("omitted", DeclaredPropertyValue::Absent),
                ] {
                    let inner_expected = if state_only {
                        DeclaredPropertyValue::Unknown(&UnknownReason::UnsupportedExpression)
                    } else {
                        expected
                    };
                    assert_eq!(
                        configuration.property(key),
                        Ok(inner_expected),
                        "{source}: {key}"
                    );
                }
            }
        }
        Ok(())
    }
}
