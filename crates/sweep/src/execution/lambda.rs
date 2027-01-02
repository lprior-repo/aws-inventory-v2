#[cfg(test)]
mod tests;
mod versions;
use crate::SweepError;
use inventory_core::{
    catalog::{
        Target,
        runtime::{CallablePlan, IdentityPlan},
    },
    record::{FieldId, KeyRef, MapRef, Record, RecordRead, RecordView, ValueRef},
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
    if !selected("ListFunctions") && catalog.lookup("lambda", "ListVersionsByFunction").is_none() {
        return Ok(None);
    }
    catalog
        .lookup("lambda", "ListFunctions")
        .map(version_field)
        .transpose()
}

pub(super) struct VersionEvidence<'a> {
    pub catalog: &'a inventory_core::catalog::runtime::RuntimeCatalog<'a>,
    pub selectors: &'a [String],
    pub bulk: bool,
    pub resume: bool,
    pub custom_endpoint: bool,
    pub page_limited: bool,
}

pub(super) fn uses_version_evidence(
    VersionEvidence {
        catalog,
        selectors,
        bulk,
        resume,
        custom_endpoint,
        page_limited,
    }: VersionEvidence<'_>,
) -> bool {
    bulk && !resume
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
            let resolved_member = member?;
            Ok::<_, SweepError>(if resolved_member.name()? == "FunctionVersion" {
                Some(resolved_member.id)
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
    let all = request.root().try_iter()?.try_fold(false, |found, entry| {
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

fn split_version_arn(arn: &str) -> Result<(&str, &str), SweepError> {
    crate::record::trusted_arn::validate_arn(arn, None)?;
    let (base, qualifier) = arn.rsplit_once(':').ok_or(SweepError::Operation(
        "Lambda version listing returned an unqualified function ARN",
    ))?;
    let mut parts = base.splitn(6, ':');
    let resource = match (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) {
        (Some("arn"), Some(_), Some("lambda"), Some(_), Some(_), Some(resource)) => resource,
        _ => {
            return Err(SweepError::Operation(
                "Lambda version listing returned a non-function ARN",
            ));
        }
    };
    resource
        .strip_prefix("function:")
        .filter(|name| !name.is_empty() && !name.contains(':'))
        .ok_or(SweepError::Operation(
            "Lambda version listing returned a malformed function ARN",
        ))?;
    Ok((base, qualifier))
}

fn arn_field(identity: &IdentityPlan, row: &dyn RecordRead) -> Result<FieldId, SweepError> {
    let IdentityPlan::Arn(path) = identity else {
        return Err(CATALOG_ERROR);
    };
    let [field] = path.as_ref() else {
        return Err(CATALOG_ERROR);
    };
    match row.root().get_field(*field)? {
        Some(ValueRef::Text(_)) => Ok(*field),
        _ => Err(SweepError::Operation("Lambda version has no function ARN")),
    }
}

pub(super) fn function_row<'a>(
    plan: &CallablePlan<'_>,
    row: RecordView<'a>,
) -> Result<Option<RecordView<'a>>, SweepError> {
    let field = arn_field(plan.identity(), &row)?;
    let Some(ValueRef::Text(arn)) = row.root().get_field(field)? else {
        return Err(SweepError::Operation("Lambda version has no function ARN"));
    };
    let (base, qualifier) = split_version_arn(arn)?;
    if qualifier != "$LATEST" {
        return if qualifier == "$LATEST.PUBLISHED"
            || (!qualifier.is_empty() && qualifier.bytes().all(|byte| byte.is_ascii_digit()))
        {
            Ok(None)
        } else {
            Err(SweepError::Operation("unexpected Lambda version qualifier"))
        };
    }
    Ok(Some(row.root().replace_text_field(field, base)?.into()))
}

pub(super) fn version_row<'a>(
    identity: &IdentityPlan,
    row: RecordView<'a>,
) -> Result<Option<RecordView<'a>>, SweepError> {
    let field = arn_field(identity, &row)?;
    let Some(ValueRef::Text(arn)) = row.root().get_field(field)? else {
        return Err(SweepError::Operation("Lambda version has no function ARN"));
    };
    let (_, qualifier) = split_version_arn(arn)?;
    match qualifier {
        "$LATEST" | "$LATEST.PUBLISHED" => Ok(None),
        value if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) => {
            Ok(Some(row))
        }
        _ => Err(SweepError::Operation("unexpected Lambda version qualifier")),
    }
}

pub(super) fn published_function(arn: &str) -> Option<&str> {
    let (base, qualifier) = split_version_arn(arn).ok()?;
    (!qualifier.is_empty() && qualifier.bytes().all(|byte| byte.is_ascii_digit())).then_some(base)
}

pub(super) fn latest_function_base(arn: &str) -> Option<&str> {
    let (base, qualifier) = split_version_arn(arn).ok()?;
    matches!(qualifier, "$LATEST" | "$LATEST.PUBLISHED").then_some(base)
}
