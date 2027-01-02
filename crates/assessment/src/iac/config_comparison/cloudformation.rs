use inventory_core::catalog::Target;
use inventory_core::catalog::runtime::{ItemPlan, PlanScope, RuntimeCatalog};
use inventory_core::inventory::{AccountId, Region, ResourceId};
use inventory_core::record::{Key, Record, Value, ValueRef};
use inventory_sdk_runtime::Context;
use inventory_wire::{OperationTarget, Services, invoke_at};

use super::{CloudFormationReadOnlyOptIn, ConfigComparisonError};
use crate::iac::cloudformation_stack::{StackId, StackRecord};

#[derive(Clone)]
pub struct CloudFormationTemplateCapture {
    pub(super) template_bytes: Box<[u8]>,
    pub(super) resources: Box<[(String, Option<ResourceId>)]>,
    pub(super) account: AccountId,
    pub(super) region: Region,
}

impl std::fmt::Debug for CloudFormationTemplateCapture {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CloudFormationTemplateCapture")
            .field("template_bytes", &"<redacted>")
            .field("resource_count", &self.resources.len())
            .field("account", &self.account)
            .field("region", &self.region)
            .finish()
    }
}

impl CloudFormationTemplateCapture {
    const MAX_RESPONSE_BYTES: usize = 1_048_576;
    const MAX_RESOURCES: usize = 100_000;
    const MAX_RESOURCE_BYTES: usize = 16 * 1_048_576;
    const MAX_PAGES: usize = 64;

    pub async fn capture(
        _read_only: CloudFormationReadOnlyOptIn,
        context: &Context,
        runtime: &RuntimeCatalog<'_>,
        stack: &StackRecord,
    ) -> Result<Self, ConfigComparisonError> {
        authorize_capture_plans(runtime)?;
        let mut services = Services::from_runtime(runtime)
            .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?;
        services
            .admit_read_operation("cloudformation", "GetTemplate")
            .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?;
        let requested_stack_id = stack.stack_id();
        let stack_id = requested_stack_id.as_str();
        let (account, region) = deployment_scope(requested_stack_id, stack.region())?;
        if context.region().to_string() != region.as_str() {
            return Err(ConfigComparisonError::DeploymentScopeInvalid);
        }
        let bounded_context = context
            .with_max_body_bytes(Self::MAX_RESPONSE_BYTES)
            .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?;
        let template_bytes = get_template(&services, &bounded_context, stack_id).await?;
        let resources = list_stack_resources(&services, &bounded_context, stack_id).await?;
        if resources.iter().any(|(logical, _)| logical.is_empty()) {
            return Err(ConfigComparisonError::CloudFormationResourceIdentityInvalid);
        }
        Ok(Self {
            template_bytes,
            resources,
            account,
            region,
        })
    }
}

async fn get_template(
    services: &Services<'_>,
    context: &Context,
    stack_id: &str,
) -> Result<Box<[u8]>, ConfigComparisonError> {
    let input = operation_input(
        services,
        "GetTemplate",
        &[("StackName", Value::Text(stack_id.to_owned()))],
    )?;
    let page = invoke_at(
        services,
        context,
        OperationTarget {
            service: "cloudformation",
            operation: "GetTemplate",
            signing_name: Some("cloudformation"),
        },
        input,
    )
    .await
    .map_err(|_| ConfigComparisonError::CloudFormationOperation("GetTemplate failed"))?;
    let output = operation_shape(services, "GetTemplate")?;
    let (_, member) = output
        .member_by_name("TemplateBody")
        .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
    let body = match page
        .record
        .root()
        .get_field(member.field)
        .map_err(ConfigComparisonError::Inventory)?
    {
        Some(ValueRef::Text(body))
            if body.len() <= CloudFormationTemplateCapture::MAX_RESPONSE_BYTES =>
        {
            body
        }
        _ => return Err(ConfigComparisonError::CloudFormationResponseInvalid),
    };
    Ok(body.as_bytes().into())
}

async fn list_stack_resources(
    services: &Services<'_>,
    context: &Context,
    stack_id: &str,
) -> Result<Box<[(String, Option<ResourceId>)]>, ConfigComparisonError> {
    let output = operation_shape(services, "ListStackResources")?;
    let (_, summaries_member) = output
        .member_by_name("StackResourceSummaries")
        .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
    let (_, token_member) = output
        .member_by_name("NextToken")
        .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
    let summary_shape = resource_summary_shape(services, output)?;
    let (_, logical) = summary_shape
        .member_by_name("LogicalResourceId")
        .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
    let (_, physical) = summary_shape
        .member_by_name("PhysicalResourceId")
        .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
    let mut resources = Vec::new();
    let mut token: Option<String> = None;
    let mut seen_tokens = std::collections::HashSet::new();
    let mut mapped_bytes = 0usize;
    for _ in 0..CloudFormationTemplateCapture::MAX_PAGES {
        let mut fields = vec![("StackName", Value::Text(stack_id.to_owned()))];
        if let Some(value) = token.as_ref() {
            fields.push(("NextToken", Value::Text(value.clone())));
        }
        let input = operation_input(services, "ListStackResources", &fields)?;
        let page = invoke_at(
            services,
            context,
            OperationTarget {
                service: "cloudformation",
                operation: "ListStackResources",
                signing_name: Some("cloudformation"),
            },
            input,
        )
        .await
        .map_err(|_| ConfigComparisonError::CloudFormationOperation("ListStackResources failed"))?;
        append_resource_page(
            &page.record,
            (summaries_member.field, logical.field, physical.field),
            &mut resources,
            &mut mapped_bytes,
        )?;
        token = next_token(&page.record, token_member.field, &mut seen_tokens)?;
        if token.is_none() {
            return finish_resource_list(resources);
        }
    }
    Err(ConfigComparisonError::CloudFormationResponseInvalid)
}

type IdentifiedResource = (String, Option<ResourceId>);

fn finish_resource_list(
    mut resources: Vec<IdentifiedResource>,
) -> Result<Box<[IdentifiedResource]>, ConfigComparisonError> {
    resources.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    if resources.windows(2).any(|window| {
        window
            .first()
            .zip(window.get(1))
            .is_some_and(|(left, right)| left.0 == right.0)
    }) {
        return Err(ConfigComparisonError::CloudFormationResourceIdentityInvalid);
    }
    Ok(resources.into_boxed_slice())
}

fn authorize_capture_plans(runtime: &RuntimeCatalog<'_>) -> Result<(), ConfigComparisonError> {
    let list_resources = runtime
        .lookup("cloudformation", "ListStackResources")
        .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
    input_field(list_resources, "StackName")?;
    if list_resources.scope() != PlanScope::Region
        || !items_are(list_resources, "StackResourceSummaries")
        || !output_has_field(list_resources, "NextToken")
        || !has_next_token(list_resources)
    {
        return Err(ConfigComparisonError::CloudFormationResponseInvalid);
    }
    Ok(())
}

fn input_field(
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    name: &str,
) -> Result<inventory_core::record::FieldId, ConfigComparisonError> {
    let Target::Shape(index) = plan
        .operation()
        .input()
        .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?
    else {
        return Err(ConfigComparisonError::CloudFormationResponseInvalid);
    };
    let shape = plan
        .service()
        .shape(index)
        .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?
        .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
    for member in shape
        .members()
        .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?
    {
        let resolved_member =
            member.map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?;
        if resolved_member
            .name()
            .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?
            == name
        {
            return Ok(resolved_member.id);
        }
    }
    Err(ConfigComparisonError::CloudFormationResponseInvalid)
}

fn output_has_field(plan: &inventory_core::catalog::runtime::CallablePlan<'_>, name: &str) -> bool {
    let Ok(Target::Shape(index)) = plan.operation().output() else {
        return false;
    };
    let Ok(Some(shape)) = plan.service().shape(index) else {
        return false;
    };
    let Ok(members) = shape.members() else {
        return false;
    };
    for member in members {
        let Ok(resolved_member) = member else {
            return false;
        };
        let Ok(member_name) = resolved_member.name() else {
            return false;
        };
        if member_name == name {
            return true;
        }
    }
    false
}

fn field_path_is(
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    path: &[inventory_core::record::FieldId],
    name: &str,
) -> bool {
    path.len() == 1
        && path
            .first()
            .is_some_and(|field| plan.service().field_name(*field).ok() == Some(name))
}

fn items_are(plan: &inventory_core::catalog::runtime::CallablePlan<'_>, name: &str) -> bool {
    matches!(plan.items(), ItemPlan::Path(path) if field_path_is(plan, path, name))
}

fn has_next_token(plan: &inventory_core::catalog::runtime::CallablePlan<'_>) -> bool {
    let tokens = &plan.pagination().tokens;
    tokens.len() == 1
        && tokens.first().is_some_and(|token| {
            token.value_type == inventory_core::catalog::runtime::TokenType::String
                && token.request_path == token.response_path
                && field_path_is(plan, &token.request_path, "NextToken")
        })
}

fn append_resource_page(
    record: &Record,
    (summaries_field, logical_field, physical_field): (
        inventory_core::record::FieldId,
        inventory_core::record::FieldId,
        inventory_core::record::FieldId,
    ),
    resources: &mut Vec<(String, Option<ResourceId>)>,
    mapped_bytes: &mut usize,
) -> Result<(), ConfigComparisonError> {
    let ValueRef::List(summaries) = record
        .root()
        .get_field(summaries_field)
        .map_err(ConfigComparisonError::Inventory)?
        .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?
    else {
        return Err(ConfigComparisonError::CloudFormationResponseInvalid);
    };
    let count = summaries
        .count()
        .map_err(ConfigComparisonError::Inventory)?;
    if count > CloudFormationTemplateCapture::MAX_RESOURCES.saturating_sub(resources.len()) {
        return Err(ConfigComparisonError::CloudFormationResponseInvalid);
    }
    for summary in summaries
        .try_iter()
        .map_err(ConfigComparisonError::Inventory)?
    {
        let ValueRef::Map(map_summary) = summary.map_err(ConfigComparisonError::Inventory)? else {
            return Err(ConfigComparisonError::CloudFormationResponseInvalid);
        };
        let Some(ValueRef::Text(logical)) = map_summary
            .get_field(logical_field)
            .map_err(ConfigComparisonError::Inventory)?
        else {
            return Err(ConfigComparisonError::CloudFormationResourceIdentityInvalid);
        };
        let physical = match map_summary
            .get_field(physical_field)
            .map_err(ConfigComparisonError::Inventory)?
        {
            None | Some(ValueRef::Null) => None,
            Some(ValueRef::Text(value)) => Some(
                ResourceId::parse(value)
                    .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?,
            ),
            _ => return Err(ConfigComparisonError::CloudFormationResourceIdentityInvalid),
        };
        let row_bytes = logical
            .len()
            .checked_add(physical.as_ref().map_or(0, |id| id.as_str().len()))
            .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
        *mapped_bytes = mapped_bytes
            .checked_add(row_bytes)
            .filter(|bytes| *bytes <= CloudFormationTemplateCapture::MAX_RESOURCE_BYTES)
            .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
        resources
            .try_reserve(1)
            .map_err(|_| ConfigComparisonError::Allocation)?;
        resources.push((logical.to_owned(), physical));
    }
    Ok(())
}

fn next_token(
    record: &Record,
    field: inventory_core::record::FieldId,
    seen: &mut std::collections::HashSet<String>,
) -> Result<Option<String>, ConfigComparisonError> {
    match record
        .root()
        .get_field(field)
        .map_err(ConfigComparisonError::Inventory)?
    {
        None | Some(ValueRef::Null) => Ok(None),
        Some(ValueRef::Text(value))
            if !value.is_empty() && value.len() <= 4096 && seen.insert(value.to_owned()) =>
        {
            Ok(Some(value.to_owned()))
        }
        _ => Err(ConfigComparisonError::CloudFormationResponseInvalid),
    }
}

fn resource_summary_shape<'a>(
    services: &'a Services<'_>,
    output: &inventory_wire::ir::ShapeIr,
) -> Result<&'a inventory_wire::ir::ShapeIr, ConfigComparisonError> {
    let member = output
        .members
        .iter()
        .find(|member| member.name.as_ref() == "StackResourceSummaries")
        .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
    let service = services
        .get("cloudformation")
        .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?;
    let list = service
        .shape(member.target)
        .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?;
    let inventory_wire::ir::ShapeKind::List(list_list) = &list.kind else {
        return Err(ConfigComparisonError::CloudFormationResponseInvalid);
    };
    service
        .shape(list_list.element.target)
        .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)
}

fn operation_shape<'a>(
    services: &'a Services<'_>,
    name: &str,
) -> Result<&'a inventory_wire::ir::ShapeIr, ConfigComparisonError> {
    let service = services
        .get("cloudformation")
        .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?;
    let operation = service
        .operation(name)
        .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
    service
        .shape(operation.output)
        .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)
}

fn operation_input(
    services: &Services<'_>,
    name: &str,
    fields: &[(&str, Value)],
) -> Result<Value, ConfigComparisonError> {
    let service = services
        .get("cloudformation")
        .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?;
    let operation = service
        .operation(name)
        .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
    let input = service
        .shape(operation.input)
        .map_err(|_| ConfigComparisonError::CloudFormationResponseInvalid)?;
    let mut values = std::collections::BTreeMap::new();
    for (current_name, value) in fields {
        let (_, member) = input
            .member_by_name(current_name)
            .ok_or(ConfigComparisonError::CloudFormationResponseInvalid)?;
        values.insert(Key::Field(member.field), value.clone());
    }
    Ok(Value::Map(values))
}

fn deployment_scope(
    stack_id: &StackId,
    stack_region: &Region,
) -> Result<(AccountId, Region), ConfigComparisonError> {
    let mut fields = stack_id.as_str().split(':');
    let (
        Some("arn"),
        Some(_partition),
        Some("cloudformation"),
        Some(region),
        Some(account),
        Some(resource),
        None,
    ) = (
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
    )
    else {
        return Err(ConfigComparisonError::DeploymentScopeInvalid);
    };
    if region != stack_region.as_str()
        || account.len() != 12
        || !account.bytes().all(|byte| byte.is_ascii_digit())
        || !resource.strip_prefix("stack/").is_some_and(|suffix| {
            suffix
                .split_once('/')
                .is_some_and(|(name, id)| !name.is_empty() && !id.is_empty() && !id.contains('/'))
        })
    {
        return Err(ConfigComparisonError::DeploymentScopeInvalid);
    }
    Ok((
        AccountId::parse(account).map_err(|_| ConfigComparisonError::DeploymentScopeInvalid)?,
        Region::parse(region).map_err(|_| ConfigComparisonError::DeploymentScopeInvalid)?,
    ))
}
