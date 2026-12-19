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

pub fn gpu_usage_product_code(service_code: u8, usage: &str) -> u8 {
    u8::from(
        (service_code == 1 && is_ec2_gpu_usage(usage))
            || (service_code == 2 && is_sagemaker_gpu_usage(usage)),
    )
}

fn is_ec2_gpu_usage(usage: &str) -> bool {
    let normalized = match usage.split_once('-') {
        Some((region, suffix)) if valid_region_token(region) => suffix,
        Some(_) => return false,
        None => usage,
    };
    let Some(instance_type) = normalized.strip_prefix("BoxUsage:") else {
        return false;
    };
    is_gpu_instance_type(instance_type)
}

fn is_sagemaker_gpu_usage(usage: &str) -> bool {
    let normalized = match usage.split_once('-') {
        Some((region, suffix)) if valid_region_token(region) => suffix,
        Some(_) => return false,
        None => usage,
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

fn valid_region_token(value: &str) -> bool {
    (2..=6).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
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
    use super::{ProductClass, classify_codes, gpu_usage_product_code};

    #[test]
    fn gpu_product_grammar_requires_exact_service_and_instance_tokens() {
        assert_eq!(gpu_usage_product_code(1, "USE1-BoxUsage:p3.2xlarge"), 1);
        assert_eq!(gpu_usage_product_code(1, "BoxUsage:g5.12xlarge"), 1);
        assert_eq!(gpu_usage_product_code(2, "ml.p4d.24xlarge"), 1);
        assert_eq!(gpu_usage_product_code(2, "USE1-Training:ml.p3.2xlarge"), 1);
        assert_eq!(gpu_usage_product_code(1, "USE1-BoxUsage:m7i.large"), 0);
        assert_eq!(gpu_usage_product_code(1, "USE1-BoxUsage:p3.fake"), 0);
        assert_eq!(gpu_usage_product_code(1, "xUSE1-BoxUsage:p3.2xlarge"), 0);
        assert_eq!(gpu_usage_product_code(1, "prefix BoxUsage:p3.2xlarge"), 0);
        assert_eq!(
            gpu_usage_product_code(2, "UnknownOperation:ml.p3.2xlarge"),
            0
        );
        assert_eq!(gpu_usage_product_code(2, "ml.m7i.large"), 0);
        assert_eq!(gpu_usage_product_code(3, "ml.p3.2xlarge"), 0);
    }

    #[test]
    fn finite_codes_preserve_unknown_products_as_unclassified() {
        assert_eq!(classify_codes(1, 1), ProductClass::Ec2Gpu);
        assert_eq!(classify_codes(2, 1), ProductClass::SageMakerGpu);
        assert_eq!(classify_codes(2, 0), ProductClass::Unclassified);
        assert_eq!(classify_codes(255, 1), ProductClass::Unclassified);
    }
}
