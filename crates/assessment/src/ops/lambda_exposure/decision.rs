use super::{LambdaExposureStatus, LambdaMilestone};
use inventory_core::inventory::ResourceKey;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(left: &str, right: &str) -> bool[left == right]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left@ == right@)))]
pub(super) fn same_runtime(left: &str, right: &str) -> bool {
    left == right
}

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
    if resource_id.starts_with("arn:") {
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
        if resource_fields
            .next()
            .is_some_and(|qualifier| !valid_lambda_qualifier(qualifier))
            || resource_fields.next().is_some()
        {
            return None;
        }
        return valid_lambda_name(name).then_some(name);
    }

    let (name, qualifier) = match resource_id.split_once(':') {
        Some((name, qualifier)) => (name, Some(qualifier)),
        None => (resource_id, None),
    };
    if qualifier.is_some_and(|value| !valid_lambda_qualifier(value)) {
        return None;
    }
    valid_lambda_name(name).then_some(name)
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
    result == (functions <= super::MAX_LAMBDA_EXPOSURE_INPUT_ENTRIES
        && calendar <= super::MAX_LAMBDA_EXPOSURE_INPUT_ENTRIES
        && (functions == 0
            || calendar <= super::MAX_LAMBDA_EXPOSURE_COMPARISONS / functions)),
))]
pub(super) fn inputs_within_limits(functions: usize, calendar: usize) -> bool {
    functions <= super::MAX_LAMBDA_EXPOSURE_INPUT_ENTRIES
        && calendar <= super::MAX_LAMBDA_EXPOSURE_INPUT_ENTRIES
        && functions
            .checked_mul(calendar)
            .is_some_and(|pairs| pairs <= super::MAX_LAMBDA_EXPOSURE_COMPARISONS)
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

#[cfg_attr(flux, flux::sig(fn(
    runtime_matches: bool,
    as_of: i64,
    milestone_date: i64,
    horizon_end: i64,
) -> bool[runtime_matches && as_of <= milestone_date && milestone_date <= horizon_end]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (runtime_matches && as_of <= milestone_date && milestone_date <= horizon_end),
))]
pub(super) fn milestone_exposes_runtime(
    runtime_matches: bool,
    as_of: i64,
    milestone_date: i64,
    horizon_end: i64,
) -> bool {
    runtime_matches && date_within_horizon(as_of, milestone_date, horizon_end)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == as_of_julian as int + horizon_days as int,
))]
#[cfg_attr(flux, flux::sig(fn(
    as_of_julian: i32,
    horizon_days: u16,
) -> i64[as_of_julian + horizon_days]))]
pub(super) fn horizon_end(as_of_julian: i32, horizon_days: u16) -> i64 {
    i64::from(as_of_julian).saturating_add(i64::from(horizon_days))
}

#[cfg_attr(
    flux,
    flux::sig(fn(
        as_of: i64,
        date: i64,
        horizon_end: i64,
    ) -> bool[as_of <= date && date <= horizon_end])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (as_of <= date && date <= horizon_end),
))]
pub(super) fn date_within_horizon(as_of: i64, date: i64, horizon_end: i64) -> bool {
    as_of <= date && date <= horizon_end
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
    if has_unknowns {
        LambdaExposureStatus::Unknown
    } else if coverage_complete {
        LambdaExposureStatus::Complete
    } else {
        LambdaExposureStatus::Incomplete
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
    status == LambdaExposureStatus::Complete && no_exposures
}

#[cfg(inventory_verus)]
verus! {
    proof fn lambda_identity_accepts_function_name_and_qualified_arn() {
        assert(lambda_identity_matches(
            "AWS::Lambda::Function",
            "123456789012",
            "us-west-2",
            "payments",
            "payments",
        ));
        assert(lambda_identity_matches(
            "aws:lambda:function",
            "123456789012",
            "us-gov-west-1",
            "arn:aws-us-gov:lambda:us-gov-west-1:123456789012:function:payments:42",
            "payments",
        ));
    }

    proof fn lambda_identity_rejects_mismatched_context_and_name() {
        assert(!lambda_identity_matches(
            "AWS::S3::Bucket",
            "123456789012",
            "us-west-2",
            "payments",
            "payments",
        ));
        assert(!lambda_identity_matches(
            "AWS::Lambda::Function",
            "123456789012",
            "us-west-2",
            "arn:aws:lambda:us-east-1:123456789012:function:payments",
            "payments",
        ));
        assert(!lambda_identity_matches(
            "AWS::Lambda::Function",
            "123456789012",
            "us-west-2",
            "arn:aws:lambda:us-west-2:999999999999:function:payments",
            "payments",
        ));
        assert(!lambda_identity_matches(
            "AWS::Lambda::Function",
            "123456789012",
            "us-west-2",
            "arn:aws:lambda:us-west-2:123456789012:function:payments:42",
            "worker",
        ));
        assert(!lambda_identity_matches(
            "AWS::Lambda::Function",
            "123456789012",
            "us-west-2",
            "arn:aws:lambda:us-west-2:123456789012:function:payments:42",
            "worker",
        ));
        assert(lambda_identity_matches(
            "AWS::Lambda::Function",
            "123456789012",
            "us-west-2",
            "arn:aws:lambda:us-west-2:123456789012:function:payments:42",
            "payments",
        ));
        assert(lambda_identity_matches(
            "AWS::Lambda::Function",
            "123456789012",
            "us-west-2",
            "arn:aws:lambda:us-west-2:123456789012:function:payments:42",
            "payments",
        ));
        assert(!lambda_identity_matches(
            "AWS::Lambda::Function",
            "123456789012",
            "global",
            "payments",
            "payments",
        ));
        assert(!lambda_identity_matches(
            "AWS::Lambda::Function",
            "123456789012",
            "us-west-2",
            "arn:aws-cn:lambda:cn-north-1:123456789012:function:payments",
            "payments",
        ));
    }

    proof fn assessment_date_is_inclusive_and_end_is_inclusive() {
        assert(date_within_horizon(100, 100, 100));
        assert(date_within_horizon(100, 101, 101));
        assert(!date_within_horizon(100, 102, 101));
    }

    proof fn matching_runtime_with_dated_milestone_inside_horizon_exposes() {
        assert(milestone_exposes_runtime(true, 2_465_000, 2_465_001, 2_465_001));
    }

    proof fn different_runtime_never_exposes() {
        assert(!milestone_exposes_runtime(false, 2_465_000, 2_465_001, 2_465_001));
    }

    proof fn milestone_after_horizon_never_exposes() {
        assert(!milestone_exposes_runtime(true, 2_465_000, 2_465_002, 2_465_001));
    }


    proof fn full_horizon_does_not_overflow_signed_julian_days(as_of_julian: i32) {
        let end = horizon_end(as_of_julian, u16::MAX);
        assert(end as int == as_of_julian as int + u16::MAX as int);
        assert(end <= i64::MAX);
        assert(end >= i64::MIN);
    }

    proof fn one_day_horizon_includes_adjacent_milestone(as_of_julian: i32) {
        let as_of = as_of_julian as i64;
        let milestone_date = as_of + 1;
        let end = horizon_end(as_of_julian, 1);
        assert(end as int == as_of_julian as int + 1);
        assert(milestone_exposes_runtime(true, as_of, milestone_date, end));
    }

    proof fn incomplete_coverage_cannot_assert_absence() {
        let status = report_status(false, false);
        assert(!absence_asserted(status, true));
    }

    proof fn unknown_lifecycle_cannot_assert_absence() {
        let status = report_status(true, true);
        assert(status == LambdaExposureStatus::Unknown);
        assert(!absence_asserted(status, true));
    }
}
