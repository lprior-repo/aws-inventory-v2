#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProductClass {
    #[cfg_attr(flux, flux::variant(ProductClass[0]))]
    Unclassified,
    #[cfg_attr(flux, flux::variant(ProductClass[1]))]
    Ec2Gpu,
    #[cfg_attr(flux, flux::variant(ProductClass[2]))]
    SageMakerGpu,
}

impl ProductClass {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unclassified => "unclassified",
            Self::Ec2Gpu => "ec2_gpu",
            Self::SageMakerGpu => "sagemaker_gpu",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (service_code == 1 && product_code == 1) ==> result == ProductClass::Ec2Gpu,
    (service_code == 2 && product_code == 1) ==> result == ProductClass::SageMakerGpu,
    (service_code != 1 || product_code != 1)
        && (service_code != 2 || product_code != 1)
        ==> result == ProductClass::Unclassified,
))]
#[cfg_attr(flux, flux::sig(fn(service_code: u8, product_code: u8) -> ProductClass[
    if service_code == 1 && product_code == 1 { 1 }
    else if service_code == 2 && product_code == 1 { 2 }
    else { 0 }
]))]
pub fn classify_codes(service_code: u8, product_code: u8) -> ProductClass {
    if service_code == 1 && product_code == 1 {
        ProductClass::Ec2Gpu
    } else if service_code == 2 && product_code == 1 {
        ProductClass::SageMakerGpu
    } else {
        ProductClass::Unclassified
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (1 <= service_code && service_code <= 2),))]
#[cfg_attr(flux, flux::sig(fn(service_code: u8) -> bool[service_code == 1 || service_code == 2]))]
pub fn known_compute_service_code(service_code: u8) -> bool {
    service_code == 1 || service_code == 2
}

pub fn compute_service_code(service: &str) -> u8 {
    if service == "AmazonEC2"
        || service == "Amazon Elastic Compute Cloud - Compute"
        || service == "Amazon Elastic Compute Cloud"
    {
        1
    } else if service == "Amazon SageMaker" || service == "AmazonSageMaker" {
        2
    } else {
        0
    }
}

pub fn gpu_usage_product_code(service_code: u8, usage: &str, region: &str) -> u8 {
    u8::from(
        (service_code == 1 && is_ec2_gpu_usage(usage, region))
            || (service_code == 2 && is_sagemaker_gpu_usage(usage, region)),
    )
}

fn is_ec2_gpu_usage(usage: &str, region: &str) -> bool {
    let normalized = match usage.split_once('-') {
        Some((token, suffix)) if valid_region_token(token, region) => suffix,
        _ => usage,
    };
    let Some(instance_type) = normalized.strip_prefix("BoxUsage:") else {
        return false;
    };
    is_gpu_instance_type(instance_type)
        || matches!(instance_type, "g4dn.metal" | "g5g.16xlarge" | "g5g.metal")
}

fn is_sagemaker_gpu_usage(usage: &str, region: &str) -> bool {
    let normalized = match usage.split_once('-') {
        Some((token, suffix)) if valid_region_token(token, region) => suffix,
        _ => usage,
    };
    let product = match normalized.split_once(':') {
        Some((operation, product)) if known_sagemaker_operation(operation) => product,
        Some(_) => return false,
        None => normalized,
    };
    let Some(instance_type) = product.strip_prefix("ml.") else {
        return false;
    };
    is_gpu_instance_type(instance_type)
}

pub(crate) fn valid_region_token(token: &str, region: &str) -> bool {
    matches!(
        (token, region),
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

fn known_sagemaker_operation(value: &str) -> bool {
    matches!(
        value,
        "Training"
            | "TrainingInstance"
            | "Hosting"
            | "HostingInstance"
            | "Processing"
            | "ProcessingInstance"
            | "Notebook"
            | "NotebookInstance"
    )
}

fn is_gpu_instance_type(value: &str) -> bool {
    let Some((family, size)) = value.split_once('.') else {
        return false;
    };
    let valid_size = match family {
        "p2" => matches!(size, "xlarge" | "8xlarge" | "16xlarge"),
        "p3" => matches!(size, "2xlarge" | "8xlarge" | "16xlarge"),
        "p3dn" => size == "24xlarge",
        "p4d" | "p4de" => size == "24xlarge",
        "p5" | "p5e" | "p5en" | "p6-b200" => size == "48xlarge",
        "g3" => matches!(size, "4xlarge" | "8xlarge" | "16xlarge"),
        "g4dn" => matches!(
            size,
            "xlarge" | "2xlarge" | "4xlarge" | "8xlarge" | "12xlarge" | "16xlarge"
        ),
        "g5" | "g6" | "g6e" => matches!(
            size,
            "xlarge"
                | "2xlarge"
                | "4xlarge"
                | "8xlarge"
                | "12xlarge"
                | "16xlarge"
                | "24xlarge"
                | "48xlarge"
        ),
        "g5g" => matches!(size, "xlarge" | "2xlarge" | "4xlarge" | "8xlarge"),
        "gr6" => matches!(size, "xlarge" | "2xlarge"),
        _ => false,
    };
    !size.contains('.') && valid_size
}

#[cfg(test)]
mod tests {
    use super::ProductClass;

    use super::{classify_codes, gpu_usage_product_code};

    #[test]
    fn gpu_product_grammar_requires_exact_service_and_instance_tokens() {
        assert_eq!(
            gpu_usage_product_code(1, "USE1-BoxUsage:p3.2xlarge", "us-east-1"),
            1
        );
        assert_eq!(
            gpu_usage_product_code(1, "BoxUsage:g5.12xlarge", "us-east-1"),
            1
        );
        assert_eq!(
            gpu_usage_product_code(1, "BoxUsage:p6-b200.48xlarge", "us-east-1"),
            1
        );
        assert_eq!(gpu_usage_product_code(2, "ml.p4d.24xlarge", "us-east-1"), 1);
        assert_eq!(
            gpu_usage_product_code(2, "USE1-Training:ml.p3.2xlarge", "us-east-1"),
            1
        );
        assert_eq!(
            gpu_usage_product_code(1, "USE1-BoxUsage:m7i.large", "us-east-1"),
            0
        );
        assert_eq!(
            gpu_usage_product_code(1, "USE1-BoxUsage:p3.fake", "us-east-1"),
            0
        );
        assert_eq!(
            gpu_usage_product_code(1, "xUSE1-BoxUsage:p3.2xlarge", "us-east-1"),
            0
        );
        assert_eq!(
            gpu_usage_product_code(1, "XX-BoxUsage:p3.2xlarge", "us-east-1"),
            0
        );
        assert_eq!(
            gpu_usage_product_code(1, "USE1-BoxUsage:p3.2xlarge", "us-west-2"),
            0
        );
        assert_eq!(
            gpu_usage_product_code(1, "prefix BoxUsage:p3.2xlarge", "us-east-1"),
            0
        );
        assert_eq!(
            gpu_usage_product_code(2, "UnknownOperation:ml.p3.2xlarge", "us-east-1"),
            0
        );
        assert_eq!(gpu_usage_product_code(2, "ml.m7i.large", "us-east-1"), 0);
        assert_eq!(gpu_usage_product_code(3, "ml.p3.2xlarge", "us-east-1"), 0);
    }

    #[test]
    fn ec2_documented_gpu_billing_types_are_classified_without_expanding_sagemaker() {
        for usage in [
            "USE1-BoxUsage:g4dn.metal",
            "USE1-BoxUsage:g5g.16xlarge",
            "USE1-BoxUsage:g5g.metal",
        ] {
            assert_eq!(gpu_usage_product_code(1, usage, "us-east-1"), 1);
            assert_eq!(gpu_usage_product_code(1, usage, "us-west-2"), 0);
            assert_eq!(gpu_usage_product_code(2, usage, "us-east-1"), 0);
            assert_eq!(gpu_usage_product_code(3, usage, "us-east-1"), 0);
        }
        for usage in [
            "USE1-BoxUsage:g4dn.metallic",
            "USE1-BoxUsage:g5g.16xlarge.extra",
            "USE1-BoxUsage:g5g.metal.extra",
        ] {
            assert_eq!(gpu_usage_product_code(1, usage, "us-east-1"), 0);
        }
        for usage in ["ml.g4dn.metal", "ml.g5g.16xlarge", "ml.g5g.metal"] {
            assert_eq!(gpu_usage_product_code(2, usage, "us-east-1"), 0);
        }
    }

    #[test]
    fn finite_codes_preserve_unknown_products_as_unclassified() {
        assert_eq!(classify_codes(1, 1), ProductClass::Ec2Gpu);
        assert_eq!(classify_codes(2, 1), ProductClass::SageMakerGpu);
        assert_eq!(classify_codes(2, 0), ProductClass::Unclassified);
        assert_eq!(classify_codes(255, 1), ProductClass::Unclassified);
    }
}
