use super::{
    BedrockModel, BedrockModelEvidence, BedrockSpendError, BedrockSpendKey, BedrockSpendOutcome,
    BedrockSpendReport, BedrockSpendSource, BedrockSpendTotal, MAX_BEDROCK_MODEL_ID_BYTES,
};
use crate::finance::cur2_adapter::{Cur2Line, MAX_CUR2_ROWS};
use crate::prices::p01::{DecimalScaled, Money, PriceError};
use core::cmp::Ordering;

#[cfg(inventory_verus)]
#[path = "decision/proofs.rs"]
mod proofs;
#[cfg(inventory_verus)]
use proofs::{
    contributions_sorted_by_keys, equal_keys_are_contiguous, sorted_contributions_are_contiguous,
    sorted_runs_are_contiguous, sources_credit_usage_zero, sources_match_fold_lines,
    total_reconciles_checked_fold, total_reconciles_sources,
};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Contribution<'row, 'data, 'model> {
    key: BedrockSpendKey<'data, 'model>,
    source: BedrockSpendSource<'data>,
    evidence: Option<BedrockModelEvidence<'row, 'data, 'model>>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(service: &str) -> bool[
    service@ == "AmazonBedrock"@ || service@ == "Amazon Bedrock"@ || service@ == "Bedrock"@
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (service@ == "AmazonBedrock"@ || service@ == "Amazon Bedrock"@ || service@ == "Bedrock"@),
))]
fn is_bedrock_service(service: &str) -> bool {
    service == "AmazonBedrock" || service == "Amazon Bedrock" || service == "Bedrock"
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(kind: &str) -> bool[
    kind@ == "Usage"@ || kind@ == "DiscountedUsage"@ || kind@ == "SavingsPlanCoveredUsage"@
        || kind@ == "Credit"@
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (kind@ == "Usage"@ || kind@ == "DiscountedUsage"@ || kind@ == "SavingsPlanCoveredUsage"@
        || kind@ == "Credit"@),
))]
fn is_spend_charge(kind: &str) -> bool {
    kind == "Usage"
        || kind == "DiscountedUsage"
        || kind == "SavingsPlanCoveredUsage"
        || kind == "Credit"
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn is_spend_charge_spec(kind: &str) -> bool {
        kind@ == "Usage"@ || kind@ == "DiscountedUsage"@ || kind@ == "SavingsPlanCoveredUsage"@
            || kind@ == "Credit"@
    }

    pub(super) closed spec fn is_bedrock_service_spec(service: &str) -> bool {
        service@ == "AmazonBedrock"@ || service@ == "Amazon Bedrock"@ || service@ == "Bedrock"@
    }

    pub(super) closed spec fn is_bedrock_region_usage_prefix_spec(prefix: Seq<u8>) -> bool {
        prefix.len() == 4
            && b'A' <= prefix[0] <= b'Z'
            && b'A' <= prefix[1] <= b'Z'
            && b'A' <= prefix[2] <= b'Z'
            && b'0' <= prefix[3] <= b'9'
    }

    pub(super) closed spec fn is_bedrock_region_prefixed_metric_spec(
        usage: &str,
        metric: &str,
    ) -> bool {
        usage@.len() > 5
            && usage@[4] == b'-'
            && is_bedrock_region_usage_prefix_spec(usage@.subrange(0, 4))
            && usage@.subrange(5, usage@.len() as int) == metric@
    }

    pub(super) closed spec fn is_bedrock_inference_metric_name_spec(metric: &str) -> bool {
        metric@ == "InputTokenCount"@ || metric@ == "OutputTokenCount"@
            || metric@ == "CacheReadInputTokenCount"@ || metric@ == "CacheWriteInputTokenCount"@
            || metric@ == "ModelInvocationInputTokenCount"@
            || metric@ == "ModelInvocationOutputTokenCount"@ || metric@ == "InvocationCount"@
    }

    pub(super) closed spec fn is_bedrock_inference_metric_spec(usage: &str) -> bool {
        is_bedrock_inference_metric_name_spec(usage)
            || is_bedrock_region_prefixed_metric_spec(usage, "InputTokenCount")
            || is_bedrock_region_prefixed_metric_spec(usage, "OutputTokenCount")
            || is_bedrock_region_prefixed_metric_spec(usage, "CacheReadInputTokenCount")
            || is_bedrock_region_prefixed_metric_spec(usage, "CacheWriteInputTokenCount")
            || is_bedrock_region_prefixed_metric_spec(usage, "ModelInvocationInputTokenCount")
            || is_bedrock_region_prefixed_metric_spec(usage, "ModelInvocationOutputTokenCount")
            || is_bedrock_region_prefixed_metric_spec(usage, "InvocationCount")
    }

    pub(super) closed spec fn bedrock_region_usage_region_matches_spec(
        usage: &str,
        region: &str,
    ) -> bool {
        usage@.len() > 5
            && usage@[4] == b'-'
            && ((usage@.subrange(0, 4) == "USE1"@ && region@ == "us-east-1"@)
                || (usage@.subrange(0, 4) == "USE2"@ && region@ == "us-east-2"@)
                || (usage@.subrange(0, 4) == "USW1"@ && region@ == "us-west-1"@)
                || (usage@.subrange(0, 4) == "USW2"@ && region@ == "us-west-2"@)
                || (usage@.subrange(0, 4) == "AFS1"@ && region@ == "af-south-1"@)
                || (usage@.subrange(0, 4) == "APE1"@ && region@ == "ap-east-1"@)
                || (usage@.subrange(0, 4) == "APE2"@ && region@ == "ap-east-2"@)
                || (usage@.subrange(0, 4) == "APN1"@ && region@ == "ap-northeast-1"@)
                || (usage@.subrange(0, 4) == "APN2"@ && region@ == "ap-northeast-2"@)
                || (usage@.subrange(0, 4) == "APN3"@ && region@ == "ap-northeast-3"@)
                || (usage@.subrange(0, 4) == "APS1"@ && region@ == "ap-southeast-1"@)
                || (usage@.subrange(0, 4) == "APS2"@ && region@ == "ap-southeast-2"@)
                || (usage@.subrange(0, 4) == "APS3"@ && region@ == "ap-south-1"@)
                || (usage@.subrange(0, 4) == "APS4"@ && region@ == "ap-southeast-3"@)
                || (usage@.subrange(0, 4) == "APS5"@ && region@ == "ap-south-2"@)
                || (usage@.subrange(0, 4) == "APS6"@ && region@ == "ap-southeast-4"@)
                || (usage@.subrange(0, 4) == "APS7"@ && region@ == "ap-southeast-5"@)
                || (usage@.subrange(0, 4) == "APS8"@ && region@ == "ap-southeast-6"@)
                || (usage@.subrange(0, 4) == "APS9"@ && region@ == "ap-southeast-7"@)
                || (usage@.subrange(0, 4) == "CAN1"@ && region@ == "ca-central-1"@)
                || (usage@.subrange(0, 4) == "CAN2"@ && region@ == "ca-west-1"@)
                || (usage@.subrange(0, 4) == "CNN1"@ && region@ == "cn-north-1"@)
                || (usage@.subrange(0, 4) == "CNN2"@ && region@ == "cn-northwest-1"@)
                || (usage@.subrange(0, 4) == "EUC1"@ && region@ == "eu-central-1"@)
                || (usage@.subrange(0, 4) == "EUC2"@ && region@ == "eu-central-2"@)
                || (usage@.subrange(0, 4) == "EUN1"@ && region@ == "eu-north-1"@)
                || (usage@.subrange(0, 4) == "EUS1"@ && region@ == "eu-south-1"@)
                || (usage@.subrange(0, 4) == "EUS2"@ && region@ == "eu-south-2"@)
                || (usage@.subrange(0, 4) == "EUW1"@ && region@ == "eu-west-1"@)
                || (usage@.subrange(0, 4) == "EUW2"@ && region@ == "eu-west-2"@)
                || (usage@.subrange(0, 4) == "EUW3"@ && region@ == "eu-west-3"@)
                || (usage@.subrange(0, 4) == "ILC1"@ && region@ == "il-central-1"@)
                || (usage@.subrange(0, 4) == "MEC1"@ && region@ == "me-central-1"@)
                || (usage@.subrange(0, 4) == "MES1"@ && region@ == "me-south-1"@)
                || (usage@.subrange(0, 4) == "MXC1"@ && region@ == "mx-central-1"@)
                || (usage@.subrange(0, 4) == "SAE1"@ && region@ == "sa-east-1"@)
                || (usage@.subrange(0, 4) == "UGW1"@ && region@ == "us-gov-west-1"@)
                || (usage@.subrange(0, 4) == "UGE1"@ && region@ == "us-gov-east-1"@))
    }

    pub(super) closed spec fn is_bedrock_inference_usage_region_matches_spec(
        usage: &str,
        region: &str,
    ) -> bool {
        is_bedrock_inference_metric_spec(usage)
            && (is_bedrock_inference_metric_name_spec(usage)
                || bedrock_region_usage_region_matches_spec(usage, region))
    }

    pub(super) closed spec fn is_bedrock_non_inference_metric_spec(usage: &str) -> bool {
        usage@ == "ProvisionedModelUnits"@
            || is_bedrock_region_prefixed_metric_spec(usage, "ProvisionedModelUnits")
    }

    pub(super) closed spec fn is_bedrock_spend_charge_spec(line: Cur2Line<'_>) -> bool {
        is_bedrock_service_spec(line.normalized().service_projection())
            && is_spend_charge_spec(line.line_item_type())
    }

    pub(super) closed spec fn is_bedrock_spend_candidate_spec(line: Cur2Line<'_>) -> bool {
        is_bedrock_spend_charge_spec(line)
            && !is_bedrock_non_inference_metric_spec(line.normalized().usage_projection())
    }

    pub(super) closed spec fn is_bedrock_inference_usage_spec(line: Cur2Line<'_>) -> bool {
        is_bedrock_spend_candidate_spec(line)
            && is_bedrock_inference_usage_region_matches_spec(
                line.normalized().usage_projection(),
                line.normalized().region_projection(),
            )
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(prefix: &str) -> bool[
    prefix@.len() == 4
        && 'A'@ <= prefix@[0] && prefix@[0] <= 'Z'@
        && 'A'@ <= prefix@[1] && prefix@[1] <= 'Z'@
        && 'A'@ <= prefix@[2] && prefix@[2] <= 'Z'@
        && '0'@ <= prefix@[3] && prefix@[3] <= '9'@
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_bedrock_region_usage_prefix_spec(prefix@),
))]
fn is_bedrock_region_usage_prefix(prefix: &str) -> bool {
    let bytes = prefix.as_bytes();
    bytes.len() == 4
        && bytes.first().is_some_and(u8::is_ascii_uppercase)
        && bytes.get(1).is_some_and(|byte| byte.is_ascii_uppercase())
        && bytes.get(2).is_some_and(|byte| byte.is_ascii_uppercase())
        && bytes.get(3).is_some_and(|byte| byte.is_ascii_digit())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(usage: &str, metric: &str) -> bool[
    usage@.len() > 5 && usage@.subrange(4, 5) == "-"@
        && is_bedrock_region_usage_prefix(usage@.subrange(0, 4))
        && usage@.subrange(5, usage@.len()) == metric@
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_bedrock_region_prefixed_metric_spec(usage, metric),
))]
fn is_bedrock_region_prefixed_metric(usage: &str, metric: &str) -> bool {
    let Some((prefix, name)) = usage.split_once('-') else {
        return false;
    };
    is_bedrock_region_usage_prefix(prefix) && name == metric
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(metric: &str) -> bool[
    metric@ == "InputTokenCount"@ || metric@ == "OutputTokenCount"@
        || metric@ == "CacheReadInputTokenCount"@ || metric@ == "CacheWriteInputTokenCount"@
        || metric@ == "ModelInvocationInputTokenCount"@
        || metric@ == "ModelInvocationOutputTokenCount"@ || metric@ == "InvocationCount"@
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_bedrock_inference_metric_name_spec(metric),
))]
fn is_bedrock_inference_metric_name(metric: &str) -> bool {
    matches!(
        metric,
        "InputTokenCount"
            | "OutputTokenCount"
            | "CacheReadInputTokenCount"
            | "CacheWriteInputTokenCount"
            | "ModelInvocationInputTokenCount"
            | "ModelInvocationOutputTokenCount"
            | "InvocationCount"
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(usage: &str) -> bool[
    is_bedrock_inference_metric_name(usage)
        || is_bedrock_region_prefixed_metric(usage, "InputTokenCount")
        || is_bedrock_region_prefixed_metric(usage, "OutputTokenCount")
        || is_bedrock_region_prefixed_metric(usage, "CacheReadInputTokenCount")
        || is_bedrock_region_prefixed_metric(usage, "CacheWriteInputTokenCount")
        || is_bedrock_region_prefixed_metric(usage, "ModelInvocationInputTokenCount")
        || is_bedrock_region_prefixed_metric(usage, "ModelInvocationOutputTokenCount")
        || is_bedrock_region_prefixed_metric(usage, "InvocationCount")
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_bedrock_inference_metric_spec(usage),
))]
fn is_bedrock_inference_metric(usage: &str) -> bool {
    is_bedrock_inference_metric_name(usage)
        || is_bedrock_region_prefixed_metric(usage, "InputTokenCount")
        || is_bedrock_region_prefixed_metric(usage, "OutputTokenCount")
        || is_bedrock_region_prefixed_metric(usage, "CacheReadInputTokenCount")
        || is_bedrock_region_prefixed_metric(usage, "CacheWriteInputTokenCount")
        || is_bedrock_region_prefixed_metric(usage, "ModelInvocationInputTokenCount")
        || is_bedrock_region_prefixed_metric(usage, "ModelInvocationOutputTokenCount")
        || is_bedrock_region_prefixed_metric(usage, "InvocationCount")
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(usage: &str, region: &str) -> bool[
    usage@.len() > 5 && usage@.subrange(4, 5) == "-"@
        && ((usage@.subrange(0, 4) == "USE1"@ && region@ == "us-east-1"@)
            || (usage@.subrange(0, 4) == "USE2"@ && region@ == "us-east-2"@)
            || (usage@.subrange(0, 4) == "USW1"@ && region@ == "us-west-1"@)
            || (usage@.subrange(0, 4) == "USW2"@ && region@ == "us-west-2"@)
            || (usage@.subrange(0, 4) == "AFS1"@ && region@ == "af-south-1"@)
            || (usage@.subrange(0, 4) == "APE1"@ && region@ == "ap-east-1"@)
            || (usage@.subrange(0, 4) == "APE2"@ && region@ == "ap-east-2"@)
            || (usage@.subrange(0, 4) == "APN1"@ && region@ == "ap-northeast-1"@)
            || (usage@.subrange(0, 4) == "APN2"@ && region@ == "ap-northeast-2"@)
            || (usage@.subrange(0, 4) == "APN3"@ && region@ == "ap-northeast-3"@)
            || (usage@.subrange(0, 4) == "APS1"@ && region@ == "ap-southeast-1"@)
            || (usage@.subrange(0, 4) == "APS2"@ && region@ == "ap-southeast-2"@)
            || (usage@.subrange(0, 4) == "APS3"@ && region@ == "ap-south-1"@)
            || (usage@.subrange(0, 4) == "APS4"@ && region@ == "ap-southeast-3"@)
            || (usage@.subrange(0, 4) == "APS5"@ && region@ == "ap-south-2"@)
            || (usage@.subrange(0, 4) == "APS6"@ && region@ == "ap-southeast-4"@)
            || (usage@.subrange(0, 4) == "APS7"@ && region@ == "ap-southeast-5"@)
            || (usage@.subrange(0, 4) == "APS8"@ && region@ == "ap-southeast-6"@)
            || (usage@.subrange(0, 4) == "APS9"@ && region@ == "ap-southeast-7"@)
            || (usage@.subrange(0, 4) == "CAN1"@ && region@ == "ca-central-1"@)
            || (usage@.subrange(0, 4) == "CAN2"@ && region@ == "ca-west-1"@)
            || (usage@.subrange(0, 4) == "CNN1"@ && region@ == "cn-north-1"@)
            || (usage@.subrange(0, 4) == "CNN2"@ && region@ == "cn-northwest-1"@)
            || (usage@.subrange(0, 4) == "EUC1"@ && region@ == "eu-central-1"@)
            || (usage@.subrange(0, 4) == "EUC2"@ && region@ == "eu-central-2"@)
            || (usage@.subrange(0, 4) == "EUN1"@ && region@ == "eu-north-1"@)
            || (usage@.subrange(0, 4) == "EUS1"@ && region@ == "eu-south-1"@)
            || (usage@.subrange(0, 4) == "EUS2"@ && region@ == "eu-south-2"@)
            || (usage@.subrange(0, 4) == "EUW1"@ && region@ == "eu-west-1"@)
            || (usage@.subrange(0, 4) == "EUW2"@ && region@ == "eu-west-2"@)
            || (usage@.subrange(0, 4) == "EUW3"@ && region@ == "eu-west-3"@)
            || (usage@.subrange(0, 4) == "ILC1"@ && region@ == "il-central-1"@)
            || (usage@.subrange(0, 4) == "MEC1"@ && region@ == "me-central-1"@)
            || (usage@.subrange(0, 4) == "MES1"@ && region@ == "me-south-1"@)
            || (usage@.subrange(0, 4) == "MXC1"@ && region@ == "mx-central-1"@)
            || (usage@.subrange(0, 4) == "SAE1"@ && region@ == "sa-east-1"@)
            || (usage@.subrange(0, 4) == "UGW1"@ && region@ == "us-gov-west-1"@)
            || (usage@.subrange(0, 4) == "UGE1"@ && region@ == "us-gov-east-1"@))
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == bedrock_region_usage_region_matches_spec(usage, region),
))]
fn bedrock_region_usage_region_matches(usage: &str, region: &str) -> bool {
    if usage.len() <= 5 {
        return false;
    }
    let Some((prefix, _)) = usage.split_once('-') else {
        return false;
    };
    matches!(
        (prefix, region),
        ("USE1", "us-east-1")
            | ("USE2", "us-east-2")
            | ("USW1", "us-west-1")
            | ("USW2", "us-west-2")
            | ("AFS1", "af-south-1")
            | ("APE1", "ap-east-1")
            | ("APE2", "ap-east-2")
            | ("APN1", "ap-northeast-1")
            | ("APN2", "ap-northeast-2")
            | ("APN3", "ap-northeast-3")
            | ("APS1", "ap-southeast-1")
            | ("APS2", "ap-southeast-2")
            | ("APS3", "ap-south-1")
            | ("APS4", "ap-southeast-3")
            | ("APS5", "ap-south-2")
            | ("APS6", "ap-southeast-4")
            | ("APS7", "ap-southeast-5")
            | ("APS8", "ap-southeast-6")
            | ("APS9", "ap-southeast-7")
            | ("CAN1", "ca-central-1")
            | ("CAN2", "ca-west-1")
            | ("CNN1", "cn-north-1")
            | ("CNN2", "cn-northwest-1")
            | ("EUC1", "eu-central-1")
            | ("EUC2", "eu-central-2")
            | ("EUN1", "eu-north-1")
            | ("EUS1", "eu-south-1")
            | ("EUS2", "eu-south-2")
            | ("EUW1", "eu-west-1")
            | ("EUW2", "eu-west-2")
            | ("EUW3", "eu-west-3")
            | ("ILC1", "il-central-1")
            | ("MEC1", "me-central-1")
            | ("MES1", "me-south-1")
            | ("MXC1", "mx-central-1")
            | ("SAE1", "sa-east-1")
            | ("UGW1", "us-gov-west-1")
            | ("UGE1", "us-gov-east-1")
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(usage: &str, region: &str) -> bool[
    is_bedrock_inference_metric(usage)
        && (is_bedrock_inference_metric_name(usage)
            || bedrock_region_usage_region_matches(usage, region))
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_bedrock_inference_usage_region_matches_spec(usage, region),
))]
fn is_bedrock_inference_usage_region_matches(usage: &str, region: &str) -> bool {
    if !is_bedrock_inference_metric(usage) {
        return false;
    }
    if is_bedrock_inference_metric_name(usage) {
        return true;
    }
    bedrock_region_usage_region_matches(usage, region)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(usage: &str) -> bool[
    usage@ == "ProvisionedModelUnits"@
        || is_bedrock_region_prefixed_metric(usage, "ProvisionedModelUnits")
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_bedrock_non_inference_metric_spec(usage),
))]
fn is_bedrock_non_inference_metric(usage: &str) -> bool {
    usage == "ProvisionedModelUnits"
        || is_bedrock_region_prefixed_metric(usage, "ProvisionedModelUnits")
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(line: &Cur2Line) -> bool[
    is_bedrock_service(line.normalized().service()) && is_spend_charge(line.line_item_type())
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_bedrock_spend_charge_spec(*line),
))]
fn is_bedrock_spend_charge(line: &Cur2Line<'_>) -> bool {
    is_bedrock_service(line.normalized().service()) && is_spend_charge(line.line_item_type())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(line: &Cur2Line) -> bool[
    is_bedrock_spend_charge(line)
        && !is_bedrock_non_inference_metric(line.normalized().usage())
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_bedrock_spend_candidate_spec(*line),
))]
fn is_bedrock_spend_candidate(line: &Cur2Line<'_>) -> bool {
    is_bedrock_spend_charge(line) && !is_bedrock_non_inference_metric(line.normalized().usage())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(line: &Cur2Line) -> bool[
    is_bedrock_service(line.normalized().service()) && is_spend_charge(line.line_item_type())
        && is_bedrock_inference_usage_region_matches(
            line.normalized().usage(), line.normalized().region(),
        )
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_bedrock_inference_usage_spec(*line),
))]
pub(super) fn is_bedrock_inference_usage(line: &Cur2Line<'_>) -> bool {
    is_bedrock_spend_candidate(line)
        && is_bedrock_inference_usage_region_matches(
            line.normalized().usage(),
            line.normalized().region(),
        )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(model_id: &str) -> bool[
    model_id@.len() <= 4096 && model_id@.len() > 2
        && model_id@.contains("."@) && !model_id@.contains(".."@)
]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (model_id.len() <= MAX_BEDROCK_MODEL_ID_BYTES
        && model_id.len() > 2 && model_id.contains('.')
        && !model_id.contains("..")),
))]
pub(super) fn valid_model_id(model_id: &str) -> bool {
    model_id.len() <= MAX_BEDROCK_MODEL_ID_BYTES
        && model_id.len() > 2
        && model_id.contains('.')
        && !model_id.contains("..")
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (model_id.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b':' | b'/')
    }) && model_id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && model_id.as_bytes().last().is_some_and(u8::is_ascii_alphanumeric)),
))]
fn valid_model_id_characters(model_id: &str) -> bool {
    model_id.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b':' | b'/')
    }) && model_id
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && model_id
            .as_bytes()
            .last()
            .is_some_and(u8::is_ascii_alphanumeric)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> valid_model_id(result.unwrap()),
))]
fn resource_model_id<'a>(line: &Cur2Line<'a>) -> Option<&'a str> {
    let resource_id = line.resource_id()?;
    let model_id = if let Some(arn) = resource_id.strip_prefix("arn:") {
        let mut fields = arn.splitn(5, ':');
        let partition = fields.next()?;
        let service = fields.next()?;
        let region = fields.next()?;
        let account = fields.next()?;
        let resource = fields.next()?;
        if !matches!(
            partition,
            "aws" | "aws-cn" | "aws-us-gov" | "aws-iso" | "aws-iso-b"
        ) || service != "bedrock"
            || region != line.normalized().region()
            || !account.is_empty()
        {
            return None;
        }
        resource.strip_prefix("foundation-model/")?
    } else {
        resource_id
    };
    (valid_model_id(model_id) && valid_model_id_characters(model_id)).then_some(model_id)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> valid_model_id(result.unwrap()),
))]
pub(super) fn observed_model_id<'a>(line: &Cur2Line<'a>) -> Option<&'a str> {
    let model_id = super::core::select_model(line.bedrock_model(), resource_model_id(line))?;
    (valid_model_id(model_id) && valid_model_id_characters(model_id)).then_some(model_id)
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn report_contains_known_model<'data, 'model>(
        report: &BedrockSpendReport<'data, 'model>,
    ) -> bool {
        exists |index: int|
            0 <= index < report.totals@.len()
                && match report.totals@[index].key.model {
                    BedrockModel::Known(_) => true,
                    BedrockModel::Unknown => false,
                }
    }

    pub(super) closed spec fn report_contains_unknown_model<'data, 'model>(
        report: &BedrockSpendReport<'data, 'model>,
    ) -> bool {
        exists |index: int|
            0 <= index < report.totals@.len()
                && report.totals@[index].key.model == BedrockModel::Unknown
    }

    pub(super) closed spec fn outcome_is_complete<'data, 'model>(
        outcome: &BedrockSpendOutcome<'data, 'model>,
    ) -> bool {
        outcome.complete
    }

    pub(super) closed spec fn has_known_model_evidence<'row, 'data, 'model>(
        lines: Seq<Cur2Line<'data>>,
        evidence: Seq<Option<BedrockModelEvidence<'row, 'data, 'model>>>,
    ) -> bool {
        lines.len() == evidence.len()
            && exists |index: int|
                0 <= index < lines.len()
                    && is_bedrock_spend_candidate_spec(lines[index])
                    && evidence[index].is_some()
    }

    pub(super) closed spec fn has_missing_model_evidence<'row, 'data, 'model>(
        lines: Seq<Cur2Line<'data>>,
        evidence: Seq<Option<BedrockModelEvidence<'row, 'data, 'model>>>,
    ) -> bool {
        lines.len() == evidence.len()
            && exists |index: int|
                0 <= index < lines.len()
                    && is_bedrock_spend_candidate_spec(lines[index])
                    && evidence[index].is_none()
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.complete
        == !has_missing_model_evidence(lines@, model_evidence@),
    result.is_ok() && has_missing_model_evidence(lines@, model_evidence@)
        ==> report_contains_unknown_model(&result->Ok_0.report),
    result.is_ok() && has_known_model_evidence(lines@, model_evidence@)
        ==> report_contains_known_model(&result->Ok_0.report),
    result.is_ok() ==> forall |total_index: int|
        0 <= total_index < result->Ok_0.report.totals@.len()
            ==> #[trigger] total_reconciles_sources(&result->Ok_0.report.totals@[total_index]),
    result.is_ok() ==> forall |total_index: int|
        0 <= total_index < result->Ok_0.report.totals@.len()
            ==> result->Ok_0.report.totals@[total_index].key().model().is_unknown()
                == !result->Ok_0.report.totals@[total_index].usage_model_known(),
))]
pub(super) fn aggregate<'row, 'data, 'model>(
    lines: &'row [Cur2Line<'data>],
    model_evidence: &[Option<BedrockModelEvidence<'row, 'data, 'model>>],
) -> Result<BedrockSpendOutcome<'data, 'model>, BedrockSpendError> {
    if lines.len() > MAX_CUR2_ROWS {
        return Err(BedrockSpendError::TooManyLines);
    }
    if model_evidence.len() != lines.len() {
        return Err(BedrockSpendError::EvidenceCountMismatch {
            lines: lines.len(),
            evidence: model_evidence.len(),
        });
    }

    let mut contributions = Vec::new();
    contributions
        .try_reserve_exact(lines.len())
        .map_err(|_| BedrockSpendError::AllocationFailure)?;
    let mut complete = true;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant forall |index: int| 0 <= index < contributions@.len()
            ==> contributions@[index].source.line_item_type() != "Credit"
                || contributions@[index].source.usage_amount().units() == 0,
    ))]
    for (line_index, line) in lines.iter().enumerate() {
        let evidence = model_evidence.get(line_index).copied().ok_or(
            BedrockSpendError::EvidenceCountMismatch {
                lines: lines.len(),
                evidence: model_evidence.len(),
            },
        )?;
        let observed_model = evidence.map(|entry| entry.model_id);
        let (model_class, model_evidence_complete) = super::core::classify_model_input(
            observed_model,
            observed_model.is_some_and(valid_model_id),
            is_bedrock_spend_candidate(line),
        );
        if let Some(evidence) = evidence
            && is_bedrock_spend_candidate(line)
            && (!is_bedrock_inference_usage(line) || !core::ptr::eq(evidence.line, line))
        {
            return Err(BedrockSpendError::EvidenceScopeMismatch {
                row_number: line.row_number(),
            });
        }
        let model = match model_class {
            super::core::ModelClass::Known(model_id) => BedrockModel::Known(model_id),
            super::core::ModelClass::Unknown => BedrockModel::Unknown,
            super::core::ModelClass::InvalidModelId => {
                return Err(BedrockSpendError::InvalidModelId {
                    row_number: line.row_number(),
                });
            }
            super::core::ModelClass::Excluded => {
                if evidence.is_some() {
                    return Err(BedrockSpendError::EvidenceScopeMismatch {
                        row_number: line.row_number(),
                    });
                }
                continue;
            }
        };
        if !model_evidence_complete {
            complete = false;
        }
        contributions.push(Contribution {
            key: BedrockSpendKey {
                model,
                payer_account: line.normalized().payer_account(),
                usage_account: line.normalized().usage_account(),
                region: line.normalized().region(),
                resource_id: line.resource_id(),
                period: line.normalized().billing_period(),
                currency: line.currency(),
            },
            source: BedrockSpendSource {
                row_number: line.row_number(),
                line_item_type: line.line_item_type(),
                usage: line.normalized().usage(),
                usage_amount: if line.line_item_type() == "Credit" {
                    DecimalScaled::from_scaled(0)
                } else {
                    line.usage_amount()
                },
                amount: line.amount(),
            },
            evidence,
        });
        #[cfg(inventory_verus)]
        proof! {
            reveal(DecimalScaled::units);
            let last = contributions@.len() - 1;
            assert(contributions@[last].source.line_item_type() == "Credit"
                ==> contributions@[last].source.usage_amount().units() == 0);
            assert forall |source_index: int| 0 <= source_index < contributions@.len()
                implies contributions@[source_index].source.line_item_type() != "Credit"
                    || contributions@[source_index].source.usage_amount().units() == 0 by {
                if source_index < last {
                    assert(contributions@[source_index].source.line_item_type() != "Credit"
                        || contributions@[source_index].source.usage_amount().units() == 0);
                } else {
                    assert(source_index == last);
                }
            }
        }
    }

    contributions.sort_unstable_by(compare_contributions);
    #[cfg(inventory_verus)]
    proof! {
        assert forall |left: int, right: int| 0 <= left < right < contributions@.len()
            implies #[trigger] compare_keys(&contributions@[left].key, &contributions@[right].key)
                != Ordering::Greater by {
            if compare_keys(&contributions@[left].key, &contributions@[right].key)
                == Ordering::Greater
            {
                assert(compare_contributions(
                    &contributions@[left],
                    &contributions@[right],
                ) == Ordering::Greater);
            }
        }
        assert(contributions_sorted_by_keys(contributions@));
        sorted_contributions_are_contiguous(contributions@);
    }
    let mut fold_lines = Vec::new();
    fold_lines
        .try_reserve_exact(contributions.len())
        .map_err(|_| BedrockSpendError::AllocationFailure)?;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant forall |line_index: int| 0 <= line_index < fold_lines@.len()
            ==> !fold_lines@[line_index].is_credit || fold_lines@[line_index].usage_units == 0,
    ))]
    for entry in contributions.iter() {
        let is_credit = entry.source.line_item_type() == "Credit";
        fold_lines.push(super::core::SpendFoldLine {
            model_known: matches!(entry.key.model, BedrockModel::Known(_)),
            row_number: entry.source.row_number(),
            usage_units: if is_credit {
                0
            } else {
                entry.source.usage_amount().scaled_units()
            },
            spend_units: entry.source.amount().scaled_units(),
            currency: entry.source.amount().currency().code(),
            is_credit,
        });
        #[cfg(inventory_verus)]
        proof! {
            let last = fold_lines@.len() - 1;
            assert(!fold_lines@[last].is_credit || fold_lines@[last].usage_units == 0);
            assert forall |line_index: int| 0 <= line_index < fold_lines@.len()
                implies !fold_lines@[line_index].is_credit || fold_lines@[line_index].usage_units == 0 by {
                if line_index < last {
                    assert(!fold_lines@[line_index].is_credit || fold_lines@[line_index].usage_units == 0);
                } else {
                    assert(line_index == last);
                }
            }
        }
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(Money::denomination);
        assert(fold_lines@ =~= contributions@.map_values(|entry: &Contribution| super::core::SpendFoldLine {
            model_known: matches!(entry.key.model, BedrockModel::Known(_)),
            row_number: entry.source.row_number(),
            usage_units: if entry.source.line_item_type() == "Credit" {
                0
            } else {
                entry.source.usage_amount().scaled_units()
            },
            spend_units: entry.source.amount().scaled_units(),
            currency: entry.source.amount().currency().code(),
            is_credit: entry.source.line_item_type() == "Credit",
        }));
    }

    let mut totals = Vec::new();
    totals
        .try_reserve_exact(contributions.len())
        .map_err(|_| BedrockSpendError::AllocationFailure)?;
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= contributions.len(),
        invariant index == 0 || index == contributions.len()
            || contributions@[index as int - 1].key != contributions@[index as int].key,
        invariant forall |total_index: int| 0 <= total_index < totals@.len()
            ==> total_reconciles_sources(&totals@[total_index]),
        decreases contributions.len() - index,
    ))]
    while index < contributions.len() {
        let Some(first) = contributions.get(index).copied() else {
            break;
        };
        let mut next = index.checked_add(1).ok_or(BedrockSpendError::Spend {
            row_number: first.source.row_number(),
            source: PriceError::Overflow,
        })?;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant index < next <= contributions.len(),
            invariant forall |group_index: int| index <= group_index < next
                ==> contributions@[group_index].key == first.key,
            decreases contributions.len() - next,
        ))]
        while next < contributions.len()
            && contributions
                .get(next)
                .is_some_and(|entry| entry.key == first.key)
        {
            next = next.checked_add(1).ok_or(BedrockSpendError::Spend {
                row_number: first.source.row_number(),
                source: PriceError::Overflow,
            })?;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert(next == contributions.len()
                || contributions@[next as int].key != first.key);
            sorted_runs_are_contiguous(contributions@, index as int, next as int);
            assert(equal_keys_are_contiguous(contributions@, index as int, next as int));
            assert forall |outside: int| 0 <= outside < contributions@.len()
                && !(index as int <= outside < next as int)
                implies contributions@[outside].key != first.key by {}
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(Money::units);
            reveal(DecimalScaled::units);
            let group = fold_lines@.subrange(index as int, next as int);
            assert(group.len() > 0);
            assert(super::core::fold_models_agree(group)) by {
                assert forall |group_index: int| 0 <= group_index < group.len()
                    implies group[group_index].model_known == group[0].model_known by {
                    let contribution_index = index as int + group_index;
                    assert(index as int <= contribution_index < next as int);
                    assert(contributions@[contribution_index].key == first.key);
                    assert(fold_lines@[contribution_index].model_known
                        == matches!(contributions@[contribution_index].key.model, BedrockModel::Known(_)));
                    assert(group[group_index] == fold_lines@[contribution_index]);
                    assert(group[0] == fold_lines@[index as int]);
                    assert(fold_lines@[contribution_index].model_known
                        == fold_lines@[index as int].model_known);
                }
            }
            assert(super::core::fold_credit_usage_zero(group)) by {
                assert forall |group_index: int| 0 <= group_index < group.len()
                    implies !group[group_index].is_credit || group[group_index].usage_units == 0 by {
                    let contribution_index = index as int + group_index;
                    assert(group[group_index] == fold_lines@[contribution_index]);
                    assert(!fold_lines@[contribution_index].is_credit
                        || fold_lines@[contribution_index].usage_units == 0);
                }
            }
            assert forall |source_index: int| 0 <= source_index < group.len()
                implies group[source_index] == fold_lines@[index as int + source_index] by {
                assert(group[source_index] == fold_lines@[(index + source_index) as int]);
            }
            assert forall |group_index: int| 0 <= group_index < group.len()
                implies group[group_index].model_known == matches!(first.key.model, BedrockModel::Known(_)) by {
                let contribution_index = index as int + group_index;
                assert(contributions@[contribution_index].key == first.key);
                assert(group[group_index] == fold_lines@[contribution_index]);
                assert(fold_lines@[contribution_index].model_known
                    == matches!(contributions@[contribution_index].key.model, BedrockModel::Known(_)));
            }
            assert(group[0].model_known == matches!(first.key.model, BedrockModel::Known(_)));
        }
        let group_len = next
            .checked_sub(index)
            .ok_or(BedrockSpendError::EmptyGroup)?;
        let folded = super::core::fold_spend_group(
            fold_lines
                .get(index..next)
                .ok_or(BedrockSpendError::EmptyGroup)?,
        )
        .map_err(|error| match error {
            super::core::SpendFoldError::EmptyGroup | super::core::SpendFoldError::InvalidGroup => {
                BedrockSpendError::EmptyGroup
            }
            super::core::SpendFoldError::CurrencyMismatch { row_number } => {
                BedrockSpendError::Spend {
                    row_number,
                    source: PriceError::CurrencyMismatch,
                }
            }
            super::core::SpendFoldError::Overflow { row_number } => BedrockSpendError::Spend {
                row_number,
                source: PriceError::Overflow,
            },
        })?;
        let usage_amount = DecimalScaled::from_scaled(folded.usage_units);
        let spend = Money::new(folded.spend_units, first.source.amount().currency());
        #[cfg(inventory_verus)]
        proof! {
            DecimalScaled::from_scaled_projections(folded.usage_units);
            Money::from_parts_projections(folded.spend_units, first.source.amount().currency());
            reveal(DecimalScaled::units);
            reveal(Money::units);
            assert(usage_amount.units() == folded.usage_units);
            assert(spend.units() == folded.spend_units);
        }

        let mut sources = Vec::new();
        sources
            .try_reserve_exact(group_len)
            .map_err(|_| BedrockSpendError::AllocationFailure)?;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant sources@.len() <= next - index,
            invariant forall |source_index: int| 0 <= source_index < sources@.len()
                ==> sources@[source_index] == contributions@[(index as int + source_index)].source,
        ))]
        for entry in contributions
            .get(index..next)
            .ok_or(BedrockSpendError::EmptyGroup)?
        {
            sources.push(entry.source);
        }
        #[cfg(inventory_verus)]
        proof! {
            assert(folded.model_known == matches!(first.key.model, BedrockModel::Known(_)));
            assert(sources@ =~= contributions@.subrange(index as int, next as int)
                .map_values(|entry: &Contribution| entry.source));
            reveal(DecimalScaled::units);
            reveal(Money::units);
            assert forall |source_index: int| 0 <= source_index < sources@.len()
                implies sources@[source_index].usage_amount().units()
                    == sources@[source_index].usage_amount().scaled_units()
                    && sources@[source_index].amount().units()
                        == sources@[source_index].amount().scaled_units() by {
                let source = sources@[source_index];
                assert(source.usage_amount() == DecimalScaled::from_scaled(source.usage_amount().units()));
                assert(source.amount() == super::Money::from_parts(source.amount().units(), source.amount().denomination()));
            }
            assert(sources_credit_usage_zero(sources@)) by {
                assert forall |source_index: int| 0 <= source_index < sources@.len()
                    implies !(sources@[source_index].line_item_type() == "Credit")
                        || sources@[source_index].usage_amount().units() == 0 by {
                    let source = sources@[source_index];
                    let contribution_index = index as int + source_index;
                    let entry = contributions@[contribution_index];
                    assert(contribution_index < next as int);
                    assert(entry.source == source);
                    assert(fold_lines@[contribution_index] == fold_lines@.subrange(
                        index as int,
                        next as int,
                    )[source_index]);
                    if source.line_item_type() == "Credit" {
                        assert(fold_lines@[contribution_index].is_credit);
                        assert(fold_lines@[contribution_index].usage_units == 0);
                        assert(source.usage_amount().scaled_units() == 0);
                        assert(source.usage_amount().units() == 0);
                    }
                }
            }
        }
        let total = BedrockSpendTotal {
            key: first.key,
            usage_amount,
            spend,
            sources,
        };
        #[cfg(inventory_verus)]
        proof! {
            let group = fold_lines@.subrange(index as int, next as int);
            assert(super::core::fold_total_reconciles(group, folded));
            assert(sources_match_fold_lines(sources@, group)) by {
                reveal(sources_match_fold_lines);
                assert(sources@.len() == group.len());
                reveal(sources_credit_usage_zero);
                reveal(super::core::fold_credit_usage_zero);
                reveal(DecimalScaled::units);
                reveal(Money::units);
                assert forall |source_index: int| 0 <= source_index < sources@.len()
                    implies #[trigger] sources@[source_index].usage_amount().units() as int == group[source_index].usage_units as int
                        && sources@[source_index].amount().units() as int == group[source_index].spend_units as int by {
                    let contribution_index = index as int + source_index;
                    let entry = contributions@[contribution_index];
                    assert(sources@[source_index] == entry.source);
                    assert(group[source_index] == fold_lines@[contribution_index]);
                    assert(group[source_index].spend_units == entry.source.amount().scaled_units());
                    assert(entry.source.amount().units() == entry.source.amount().scaled_units());
                    if entry.source.line_item_type() == "Credit" {
                        assert(entry.source.usage_amount().units() == 0);
                        assert(group[source_index].is_credit);
                        assert(group[source_index].usage_units == 0);
                    } else {
                        assert(group[source_index].usage_units == entry.source.usage_amount().scaled_units());
                        assert(entry.source.usage_amount().units() == entry.source.usage_amount().scaled_units());
                    }
                };
            }
            total_reconciles_checked_fold(&total, folded, group);
            assert(total_reconciles_sources(&total));
            assert(total.key().model() == first.key.model);
            assert(total.usage_model_known() == matches!(first.key.model, BedrockModel::Known(_)));
            assert(total.usage_model_known() == folded.model_known);
            if next < contributions.len() {
                assert(contributions@[next as int].key != first.key);
                assert(contributions@[next as int - 1].key == first.key);
            }
        }
        totals.push(total);
        index = next;
    }

    let report = BedrockSpendReport { totals };
    Ok(BedrockSpendOutcome { complete, report })
}

fn compare_contributions(
    left: &Contribution<'_, '_, '_>,
    right: &Contribution<'_, '_, '_>,
) -> Ordering {
    compare_keys(&left.key, &right.key)
        .then_with(|| left.source.row_number().cmp(&right.source.row_number()))
        .then_with(|| {
            left.source
                .amount()
                .scaled_units()
                .cmp(&right.source.amount().scaled_units())
        })
        .then_with(|| {
            left.source
                .usage_amount()
                .scaled_units()
                .cmp(&right.source.usage_amount().scaled_units())
        })
}

fn compare_keys(left: &BedrockSpendKey<'_, '_>, right: &BedrockSpendKey<'_, '_>) -> Ordering {
    left.model
        .cmp(&right.model)
        .then_with(|| left.payer_account.cmp(right.payer_account))
        .then_with(|| left.usage_account.cmp(&right.usage_account))
        .then_with(|| left.region.cmp(right.region))
        .then_with(|| left.resource_id.cmp(&right.resource_id))
        .then_with(|| left.period.year().cmp(&right.period.year()))
        .then_with(|| left.period.month().cmp(&right.period.month()))
        .then_with(|| left.currency.code().cmp(&right.currency.code()))
}
