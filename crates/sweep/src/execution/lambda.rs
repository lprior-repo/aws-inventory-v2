mod versions;
use crate::SweepError;
use inventory_core::{
    catalog::{
        Target,
        runtime::{CallablePlan, IdentityPlan},
    },
    record::{FieldId, Key, KeyRef, MapRef, Record, RecordRead, RecordView, Value, ValueRef},
};
use inventory_engine::inventory::WorkSpec;
pub(super) use versions::Versions;

const CATALOG_ERROR: SweepError = SweepError::InvalidConfig(
    "Lambda bulk inventory requires the function_versions catalog emission; rebuild the catalog or use --details",
);

pub(super) fn is_listing(plan: &CallablePlan<'_>) -> bool {
    plan.service_name() == "lambda" && plan.operation_name() == "ListFunctions"
}

pub(super) fn bulk_version_field(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    selectors: &[String],
) -> Result<Option<FieldId>, SweepError> {
    let selected = |operation: &str| {
        selectors
            .iter()
            .any(|selector| selector.split_once(':') == Some(("lambda", operation)))
    };
    if selected("ListVersionsByFunction") {
        return Ok(None);
    }
    if !selected("ListFunctions")
        && catalog
            .lookup("lambda", "ListVersionsByFunction")
            .is_none()
    {
        return Ok(None);
    }
    catalog
        .lookup("lambda", "ListFunctions")
        .map(version_field)
        .transpose()
}

pub(super) fn uses_version_evidence(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    selectors: &[String],
    bulk: bool,
    resume: bool,
    custom_endpoint: bool,
    page_limited: bool,
) -> bool {
    bulk
        && !resume
        && !custom_endpoint
        && !page_limited
        && catalog
            .lookup("lambda", "ListProvisionedConcurrencyConfigs")
            .is_some()
        && !selectors
            .iter()
            .any(|selector| selector == "lambda:ListProvisionedConcurrencyConfigs")
}
pub(super) fn version_field(plan: &CallablePlan<'_>) -> Result<FieldId, SweepError> {
    if !plan.resource_emissions().iter().any(|emission| {
        emission.key() == "function_versions"
            && emission.kind().as_str() == "AWS::Lambda::Version"
            && emission.items() == plan.items()
            && emission.identity() == plan.identity()
    }) {
        return Err(CATALOG_ERROR);
    }
    let Target::Shape(index) = plan.operation().input()? else {
        return Err(CATALOG_ERROR);
    };
    let shape = plan.service().shape(index)?.ok_or(CATALOG_ERROR)?;
    shape
        .members()?
        .try_fold(None, |field, member| {
            let member = member?;
            Ok::<_, SweepError>(if member.name()? == "FunctionVersion" {
                Some(member.id)
            } else {
                field
            })
        })?
        .ok_or(CATALOG_ERROR)
}

pub(super) fn bind_all(root: &mut WorkSpec, field: FieldId) -> Result<(), SweepError> {
    let bindings =
        Record::from_map_ref_with_text_field(MapRef::from_bytes(root.bindings())?, field, "ALL")?;
    *root = WorkSpec::new(
        root.sweep().clone(),
        root.scope().clone(),
        None,
        bindings.into_bytes(),
    )?;
    Ok(())
}

pub(super) fn is_bulk(plan: &CallablePlan<'_>, request: &Record) -> Result<bool, SweepError> {
    if !is_listing(plan) {
        return Ok(false);
    }
    let all = request.root().iter()?.try_fold(false, |found, entry| {
        Ok::<_, SweepError>(
            found
                || matches!(entry?, (KeyRef::Field(field), ValueRef::Text("ALL"))
            if plan.service().field_name(field)? == "FunctionVersion"),
        )
    })?;
    if all {
        version_field(plan)?;
    }
    Ok(all)
}

pub(super) fn function_row<'a>(
    plan: &CallablePlan<'_>,
    row: RecordView<'a>,
) -> Result<Option<RecordView<'a>>, SweepError> {
    let IdentityPlan::Arn(path) = plan.identity() else {
        return Err(CATALOG_ERROR);
    };
    let [field] = path.as_ref() else {
        return Err(CATALOG_ERROR);
    };
    let Some(ValueRef::Text(arn)) = row.root().get_field(*field)? else {
        return Err(SweepError::Operation("Lambda version has no function ARN"));
    };
    let (base, qualifier) = arn
        .rsplit_once(':')
        .filter(|(base, _)| {
            base.split_once(":function:")
                .is_some_and(|(_, name)| !name.is_empty() && !name.contains(':'))
        })
        .ok_or(SweepError::Operation(
            "Lambda bulk listing returned an unqualified ARN",
        ))?;
    if qualifier != "$LATEST" {
        return if qualifier == "$LATEST.PUBLISHED"
            || (!qualifier.is_empty() && qualifier.bytes().all(|byte| byte.is_ascii_digit()))
        {
            Ok(None)
        } else {
            Err(SweepError::Operation("unexpected Lambda version qualifier"))
        };
    }
    let Value::Map(mut fields) = ValueRef::Map(row.root()).to_value()? else {
        return Err(SweepError::Operation("Lambda function row is not a map"));
    };
    let Some(Value::Text(function)) = fields.get_mut(&Key::Field(*field)) else {
        return Err(SweepError::Operation("Lambda function ARN is not text"));
    };
    function.truncate(base.len());
    Ok(Some(Record::encode(&Value::Map(fields))?.into()))
}
