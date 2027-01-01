use super::{LambdaExposureStatus, LambdaMilestone};
use inventory_core::inventory::ResourceKey;

mod pure;

pub(super) use pure::{horizon_end, milestone_exposes_runtime, same_runtime};

#[cfg_attr(flux, flux::sig(fn(left: &str, right: &str) -> bool[left == right]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left@ == right@)))]
fn same_function_name(left: &str, right: &str) -> bool {
    left == right
}

#[cfg_attr(flux, flux::sig(fn(name: &str) -> bool[!name.is_empty() && name.len() <= 64]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (!name@.is_empty() && name@.len() <= 64),
))]
fn valid_lambda_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

#[cfg_attr(inventory_verus, verus_verify)]
fn valid_lambda_partition(partition: &str) -> bool {
    if partition == "aws" {
        return true;
    }
    let Some(suffix) = partition.strip_prefix("aws-") else {
        return false;
    };
    !suffix.is_empty()
        && !suffix.starts_with('-')
        && !suffix.ends_with('-')
        && !suffix.as_bytes().windows(2).any(|pair| pair == b"--")
        && suffix
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

#[cfg_attr(inventory_verus, verus_verify)]
fn lambda_partition_matches_region(partition: &str, region: &str) -> bool {
    match partition {
        "aws" => {
            !region.starts_with("us-gov-")
                && !region.starts_with("cn-")
                && !region.starts_with("us-iso-")
                && !region.starts_with("us-isob-")
                && !region.starts_with("eu-isoe-")
                && !region.starts_with("us-isof-")
                && !region.starts_with("eusc-")
        }
        "aws-us-gov" => region.starts_with("us-gov-"),
        "aws-cn" => region.starts_with("cn-"),
        "aws-iso" => region.starts_with("us-iso-"),
        "aws-iso-b" => region.starts_with("us-isob-"),
        "aws-iso-e" => region.starts_with("eu-isoe-"),
        "aws-iso-f" => region.starts_with("us-isof-"),
        "aws-eusc" => region.starts_with("eusc-"),
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn valid_lambda_qualifier(qualifier: &str) -> bool {
    qualifier == "$LATEST"
        || (!qualifier.is_empty()
            && qualifier.len() <= 128
            && qualifier
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (kind@ == "AWS::Lambda::Function"@ || kind@ == "aws:lambda:function"@),
))]
fn lambda_kind_supported(kind: &str) -> bool {
    kind == "AWS::Lambda::Function" || kind == "aws:lambda:function"
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (region@ != "global"),
))]
fn lambda_region_is_regional(region: &str) -> bool {
    region != "global"
}

#[cfg_attr(inventory_verus, verus_verify)]
fn lambda_name_from_resource_id<'a>(
    resource_id: &'a str,
    account: &str,
    region: &str,
) -> Option<&'a str> {
    lambda_function_identity(resource_id, account, region).map(|identity| identity.name)
}

pub(super) fn lambda_function_identity<'a>(
    resource_id: &'a str,
    account: &str,
    region: &str,
) -> Option<super::LambdaFunctionIdentity<'a>> {
    let name = if resource_id.starts_with("arn:") {
        let mut fields = resource_id.splitn(6, ':');
        if fields.next() != Some("arn") {
            return None;
        }
        let partition = fields.next()?;
        if !valid_lambda_partition(partition)
            || !fields.next().is_some_and(|service| service == "lambda")
            || !fields.next().is_some_and(|arn_region| arn_region == region)
            || !fields
                .next()
                .is_some_and(|arn_account| arn_account == account)
            || !lambda_partition_matches_region(partition, region)
        {
            return None;
        }
        let resource = fields.next()?;
        let mut resource_fields = resource.split(':');
        if resource_fields.next() != Some("function") {
            return None;
        }
        let name = resource_fields.next()?;
        let qualifier = resource_fields.next();
        if resource_fields.next().is_some()
            || qualifier.is_some_and(|value| !valid_lambda_qualifier(value))
        {
            return None;
        }
        (name, qualifier)
    } else {
        let (name, qualifier) = match resource_id.split_once(':') {
            Some((name, qualifier)) => (name, Some(qualifier)),
            None => (resource_id, None),
        };
        if qualifier.is_some_and(|value| !valid_lambda_qualifier(value)) {
            return None;
        }
        (name, qualifier)
    };
    let (inner_name, qualifier) = name;
    valid_lambda_name(inner_name).then_some(super::LambdaFunctionIdentity {
        name: inner_name,
        qualifier,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match name {
        Some(resource_name) => kind_supported
            && region_regional
            && reported_name_valid
            && resource_name@ == reported_name@,
        None => false,
    },
))]
fn lambda_identity_contract(
    name: Option<&str>,
    kind_supported: bool,
    region_regional: bool,
    reported_name_valid: bool,
    reported_name: &str,
) -> bool {
    match name {
        Some(resource_name) => {
            kind_supported
                && region_regional
                && reported_name_valid
                && same_function_name(resource_name, reported_name)
        }
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == lambda_identity_contract(
        lambda_name_from_resource_id(resource_id, account, region),
        lambda_kind_supported(kind),
        lambda_region_is_regional(region),
        valid_lambda_name(reported_name),
        reported_name,
    ),
))]
pub(super) fn lambda_identity_matches(
    kind: &str,
    account: &str,
    region: &str,
    resource_id: &str,
    reported_name: &str,
) -> bool {
    if !lambda_kind_supported(kind) {
        return false;
    }
    if !lambda_region_is_regional(region) || !valid_lambda_name(reported_name) {
        return false;
    }
    match lambda_name_from_resource_id(resource_id, account, region) {
        Some(identity_name) => same_function_name(identity_name, reported_name),
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == lambda_identity_matches(
        function.kind.as_str(),
        function.account.as_str(),
        function.region.as_str(),
        function.id.as_str(),
        reported_name,
    ),
))]
pub(super) fn valid_lambda_identity(function: &ResourceKey, reported_name: &str) -> bool {
    lambda_identity_matches(
        function.kind.as_str(),
        function.account.as_str(),
        function.region.as_str(),
        function.id.as_str(),
        reported_name,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == pure::spec_inputs_within_limits(
        functions as int,
        calendar as int,
        super::MAX_LAMBDA_EXPOSURE_INPUT_ENTRIES as int,
        super::MAX_LAMBDA_EXPOSURE_COMPARISONS as int,
    ),
))]
pub(super) fn inputs_within_limits(functions: usize, calendar: usize) -> bool {
    pure::inputs_within_limits(
        functions,
        calendar,
        super::MAX_LAMBDA_EXPOSURE_INPUT_ENTRIES,
        super::MAX_LAMBDA_EXPOSURE_COMPARISONS,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (
        unknown.function == function.function
        && unknown.function_name@ == function.function_name@
        && unknown.runtime == function.runtime
    ),
))]
pub(super) fn unknown_matches_function(
    unknown: &super::LambdaUnknownLifecycle<'_>,
    function: &super::LambdaRuntimeUse<'_>,
) -> bool {
    unknown.function == function.function
        && unknown.function_name == function.function_name
        && unknown.runtime == function.runtime
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (
        exposure.function == function.function
        && exposure.function_name@ == function.function_name@
        && exposure.runtime == function.runtime
        && exposure.milestone_kind == milestone.kind()
        && exposure.milestone_date == milestone.date()
        && exposure.milestone_source_id@ == milestone.source_id()@
        && milestone_exposes_runtime(
            same_runtime(function.runtime.as_str(), milestone.runtime().as_str()),
            as_of,
            milestone.date().to_julian_day() as i64,
            horizon_end,
        )
    ),
))]
pub(super) fn exposure_matches_input_pair(
    exposure: &super::LambdaExposure<'_>,
    function: &super::LambdaRuntimeUse<'_>,
    milestone: &LambdaMilestone,
    as_of: i64,
    horizon_end: i64,
) -> bool {
    exposure.function == function.function
        && exposure.function_name == function.function_name
        && exposure.runtime == function.runtime
        && exposure.milestone_kind == milestone.kind()
        && exposure.milestone_date == milestone.date()
        && exposure.milestone_source_id == milestone.source_id()
        && milestone_exposes_runtime(
            same_runtime(function.runtime.as_str(), milestone.runtime().as_str()),
            as_of,
            i64::from(milestone.date().to_julian_day()),
            horizon_end,
        )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.function == function.function
    && result.function_name@ == function.function_name@
    && result.runtime == function.runtime
    && result.milestone_kind == milestone.kind()
    && result.milestone_date == milestone.date()
    && result.milestone_source_id@ == milestone.source_id()@,
))]
pub(super) fn exposure_for_milestone<'a>(
    function: &super::LambdaRuntimeUse<'a>,
    milestone: &'a LambdaMilestone,
) -> super::LambdaExposure<'a> {
    super::LambdaExposure {
        function: function.function,
        function_name: function.function_name,
        runtime: function.runtime,
        milestone_kind: milestone.kind(),
        milestone_date: milestone.date(),
        milestone_source_id: milestone.source_id(),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    coverage_complete: bool,
    has_unknowns: bool,
) -> LambdaExposureStatus[
    if has_unknowns { 2 } else if coverage_complete { 0 } else { 1 }
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        LambdaExposureStatus::Unknown => has_unknowns,
        LambdaExposureStatus::Complete => coverage_complete && !has_unknowns,
        LambdaExposureStatus::Incomplete => !coverage_complete && !has_unknowns,
    },
))]
pub(super) fn report_status(coverage_complete: bool, has_unknowns: bool) -> LambdaExposureStatus {
    match pure::report_status_code(coverage_complete, has_unknowns) {
        2 => LambdaExposureStatus::Unknown,
        0 => LambdaExposureStatus::Complete,
        _ => LambdaExposureStatus::Incomplete,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(status: LambdaExposureStatus, no_exposures: bool) -> bool[
    status == LambdaExposureStatus::Complete && no_exposures
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (status == LambdaExposureStatus::Complete && no_exposures),
))]
pub(super) fn absence_asserted(status: LambdaExposureStatus, no_exposures: bool) -> bool {
    pure::absence_asserted(
        status == LambdaExposureStatus::Complete,
        status == LambdaExposureStatus::Unknown,
        no_exposures,
    )
}
