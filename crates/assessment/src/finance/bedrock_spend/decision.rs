use super::{
    BedrockModel, BedrockModelEvidence, BedrockSpendError, BedrockSpendKey, BedrockSpendOutcome,
    BedrockSpendReport, BedrockSpendSource, BedrockSpendTotal, MAX_BEDROCK_MODEL_ID_BYTES,
};
use crate::finance::cur2_adapter::{Cur2Line, MAX_CUR2_ROWS};
use core::cmp::Ordering;

#[derive(Clone, Copy)]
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
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (kind@ == "Usage"@ || kind@ == "DiscountedUsage"@ || kind@ == "SavingsPlanCoveredUsage"@),
))]
fn is_usage_charge(kind: &str) -> bool {
    kind == "Usage" || kind == "DiscountedUsage" || kind == "SavingsPlanCoveredUsage"
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn is_usage_charge_spec(kind: &str) -> bool {
        kind@ == "Usage"@ || kind@ == "DiscountedUsage"@ || kind@ == "SavingsPlanCoveredUsage"@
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

    pub(super) closed spec fn is_bedrock_usage_charge_spec(line: Cur2Line<'_>) -> bool {
        is_bedrock_service_spec(line.normalized().service_projection())
            && is_usage_charge_spec(line.line_item_type())
    }

    pub(super) closed spec fn is_bedrock_spend_candidate_spec(line: Cur2Line<'_>) -> bool {
        is_bedrock_usage_charge_spec(line)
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
    is_bedrock_service(line.normalized().service()) && is_usage_charge(line.line_item_type())
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_bedrock_usage_charge_spec(*line),
))]
fn is_bedrock_usage_charge(line: &Cur2Line<'_>) -> bool {
    is_bedrock_service(line.normalized().service()) && is_usage_charge(line.line_item_type())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(line: &Cur2Line) -> bool[
    is_bedrock_usage_charge(line)
        && !is_bedrock_non_inference_metric(line.normalized().usage())
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == is_bedrock_spend_candidate_spec(*line),
))]
fn is_bedrock_spend_candidate(line: &Cur2Line<'_>) -> bool {
    is_bedrock_usage_charge(line) && !is_bedrock_non_inference_metric(line.normalized().usage())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(line: &Cur2Line) -> bool[
    is_bedrock_service(line.normalized().service()) && is_usage_charge(line.line_item_type())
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
pub(super) fn observed_model_id<'a>(line: &Cur2Line<'a>) -> Option<&'a str> {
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
#[cfg_attr(flux, flux::sig(fn(model_id: Option<&str>) -> BedrockModel[
    if model_id.is_some() { 1 } else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match model_id {
        Some(value) => BedrockModel::Known(value),
        None => BedrockModel::Unknown,
    },
))]
fn resolve_model_id<'model>(model_id: Option<&'model str>) -> BedrockModel<'model> {
    match model_id {
        Some(model_id) => BedrockModel::Known(model_id),
        None => BedrockModel::Unknown,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn report_contains_unknown_model<'data, 'model>(
        report: &BedrockSpendReport<'data, 'model>,
    ) -> bool {
        exists|index: int|
            0 <= index < report.totals@.len()
                && report.totals@[index].key.model == BedrockModel::Unknown
    }

    pub(super) closed spec fn outcome_is_complete<'data, 'model>(
        outcome: &BedrockSpendOutcome<'data, 'model>,
    ) -> bool {
        outcome.complete
    }

    pub(super) closed spec fn contains_unknown_model<'data, 'model>(
        outcome: &BedrockSpendOutcome<'data, 'model>,
    ) -> bool {
        report_contains_unknown_model(&outcome.report)
    }

    pub(super) closed spec fn has_missing_model_evidence<'row, 'data, 'model>(
        lines: Seq<Cur2Line<'data>>,
        evidence: Seq<Option<BedrockModelEvidence<'row, 'data, 'model>>>,
    ) -> bool {
        lines.len() == evidence.len()
            && exists|index: int|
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
    for (index, line) in lines.iter().enumerate() {
        let evidence =
            model_evidence
                .get(index)
                .copied()
                .ok_or(BedrockSpendError::EvidenceCountMismatch {
                    lines: lines.len(),
                    evidence: model_evidence.len(),
                })?;
        if !is_bedrock_spend_candidate(line) {
            if evidence.is_some() {
                return Err(BedrockSpendError::EvidenceScopeMismatch {
                    row_number: line.row_number(),
                });
            }
            continue;
        }
        if let Some(evidence) = evidence
            && (!is_bedrock_inference_usage(line)
                || !core::ptr::eq(evidence.line, line)
                || observed_model_id(line) != Some(evidence.model_id))
        {
            return Err(BedrockSpendError::EvidenceScopeMismatch {
                row_number: line.row_number(),
            });
        }
        let model = resolve_model_id(evidence.map(|entry| entry.model_id));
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
                usage: line.normalized().usage(),
                usage_amount: line.usage_amount(),
                amount: line.amount(),
            },
            evidence,
        });
    }

    contributions.sort_unstable_by(compare_contributions);
    let mut totals = Vec::new();
    totals
        .try_reserve_exact(contributions.len())
        .map_err(|_| BedrockSpendError::AllocationFailure)?;
    let mut index = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= contributions.len(),
        decreases contributions.len() - index,
    ))]
    while index < contributions.len() {
        let Some(first) = contributions.get(index).copied() else {
            break;
        };
        let mut spend = first.source.amount();
        let mut sources = Vec::new();
        sources
            .try_reserve_exact(1)
            .map_err(|_| BedrockSpendError::AllocationFailure)?;
        sources.push(first.source);
        let mut next = index.saturating_add(1);
        while let Some(entry) = contributions
            .get(next)
            .filter(|entry| entry.key == first.key)
        {
            spend = spend.checked_add(entry.source.amount()).map_err(|source| {
                BedrockSpendError::Spend {
                    row_number: entry.source.row_number(),
                    source,
                }
            })?;
            sources
                .try_reserve(1)
                .map_err(|_| BedrockSpendError::AllocationFailure)?;
            sources.push(entry.source);
            next = next.saturating_add(1);
        }
        totals.push(BedrockSpendTotal {
            key: first.key,
            spend,
            sources,
        });
        index = next;
    }

    let report = BedrockSpendReport { totals };
    let complete = !contributions.iter().any(|entry| entry.evidence.is_none());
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
