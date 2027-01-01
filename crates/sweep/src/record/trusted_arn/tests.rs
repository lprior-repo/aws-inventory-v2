use super::*;
type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn aws_catalog_arn_requires_the_expected_partition_service_and_resource() -> TestResult {
    let region = RegionId::parse("us-east-1")?;
    for arn in [
        "arn:aws-cn:guardduty::aws:detection-rule/custom/rule",
        "arn:aws:guardduty:us-east-1:aws:detection-rule/custom/rule",
        "arn:aws:guardduty::123456789012:detection-rule/custom/rule",
        "arn:aws:guardduty::aws:detection-rule/custom/",
        "arn:aws:guardduty::aws:detection-rule/unexpected/rule",
        "arn:aws:billingconductor::aws:pricingplan/default",
    ] {
        assert!(!is_aws_catalog_arn(arn, "guardduty", &region), "{arn}");
    }
    Ok(())
}

#[test]
fn official_queue_endpoint_families_retain_case_sensitive_names() -> TestResult {
    let account = AccountId::parse("123456789012")?;
    for (region, host) in [
        ("us-east-1", "sqs.us-east-1.amazonaws.com"),
        ("us-east-1", "sqs-fips.us-east-1.api.aws"),
        ("us-east-1", "queue.amazonaws.com"),
        ("eu-west-1", "eu-west-1.queue.amazonaws.com"),
        ("cn-north-1", "sqs.cn-north-1.amazonaws.com.cn"),
        ("cn-north-1", "sqs.cn-north-1.api.amazonwebservices.com.cn"),
        ("us-iso-east-1", "sqs.us-iso-east-1.c2s.ic.gov"),
    ] {
        let parsed_region = RegionId::parse(region)?;
        let trusted = IdentityContext {
            account: &account,
            region: &parsed_region,
        };
        assert_eq!(
            queue_url(
                &format!("https://{host}/123456789012/MyQueue.fifo"),
                &trusted
            )?,
            "MyQueue.fifo"
        );
    }
    Ok(())
}
#[test]
fn queue_url_rejects_spoofing_cross_scope_and_ambiguous_separators() -> TestResult {
    let account = AccountId::parse("123456789012")?;
    let region = RegionId::parse("us-east-1")?;
    let trusted = IdentityContext {
        account: &account,
        region: &region,
    };
    for url in [
        "http://sqs.us-east-1.amazonaws.com/123456789012/Queue",
        "https://sqs.us-east-1.amazonaws.com.evil.test/123456789012/Queue",
        "https://user@sqs.us-east-1.amazonaws.com/123456789012/Queue",
        "https://sqs.us-east-1.amazonaws.com:443/123456789012/Queue",
        "https://sqs.us-east-2.amazonaws.com/123456789012/Queue",
        "https://sqs.us-east-1.amazonaws.com/999999999999/Queue",
        "https://sqs.us-east-1.amazonaws.com/123456789012/Queue%2fOther",
        "https://sqs.us-east-1.amazonaws.com/123456789012/Queue/Other",
        "https://sqs.us-east-1.amazonaws.com/123456789012/Queue?x=1",
        "https://sqs.us-east-1.amazonaws.com/123456789012/Queue#fragment",
        "https://sqs.us-east-1.amazonaws.com/123456789012/",
    ] {
        assert!(queue_url(url, &trusted).is_err(), "{url}");
    }
    Ok(())
}
#[test]
fn selected_queue_arn_must_match_requested_queue_and_resource_type() -> TestResult {
    let account = AccountId::parse("123456789012")?;
    let region = RegionId::parse("us-east-1")?;
    let trusted = IdentityContext {
        account: &account,
        region: &region,
    };
    let url = "https://sqs.us-east-1.amazonaws.com/123456789012/Queue";
    assert!(
        validate_resource_arn(
            "arn:aws:sqs:us-east-1:123456789012:Queue",
            &ArnResourceKind::SqsQueue,
            &trusted,
            Some(url)
        )
        .is_ok()
    );
    for arn in [
        "arn:aws:sqs:us-east-1:123456789012:Other",
        "arn:aws:sns:us-east-1:123456789012:Queue",
        "arn:aws:sqs:us-west-2:123456789012:Queue",
        "arn:aws-cn:sqs:us-east-1:123456789012:Queue",
        "arn:aws:sqs:us-east-1:999999999999:Queue",
        "arn:aws:sqs:us-east-1:123456789012:Queue:extra",
    ] {
        assert!(
            validate_resource_arn(arn, &ArnResourceKind::SqsQueue, &trusted, Some(url)).is_err(),
            "{arn}"
        );
    }
    assert!(
        validate_resource_arn(
            "arn:aws:sqs:us-east-1:123456789012:Queue",
            &ArnResourceKind::SqsQueue,
            &trusted,
            None
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn global_domain_scope_preserves_account_and_regional_resource_boundaries() -> TestResult {
    let account = AccountId::parse("123456789012")?;
    let region = RegionId::parse("us-east-1")?;
    let trusted = IdentityContext {
        account: &account,
        region: &region,
    };
    validate_arn(
        "arn:aws:lightsail:global:123456789012:Domain/seed",
        Some(&trusted),
    )?;
    for arn in [
        "arn:aws:lightsail:global:999999999999:Domain/seed",
        "arn:aws-cn:lightsail:global:123456789012:Domain/seed",
        "arn:aws:lightsail:eu-west-1:123456789012:Domain/seed",
        "arn:aws:lightsail:global:123456789012:Instance/seed",
        "arn:aws:ec2:global:123456789012:Domain/seed",
    ] {
        assert!(validate_arn(arn, Some(&trusted)).is_err(), "{arn}");
    }
    Ok(())
}

#[test]
fn partition_resolves_known_regions_and_rejects_unrecognised_prefixes() {
    for (region, expected) in [
        ("us-east-1", "aws"),
        ("ca-west-1", "aws"),
        ("il-central-1", "aws"),
        ("us-gov-west-1", "aws-us-gov"),
        ("cn-north-1", "aws-cn"),
        ("us-iso-east-1", "aws-iso"),
        ("us-isob-east-1", "aws-iso-b"),
        ("us-isof-south-1", "aws-iso-f"),
        ("eu-isoe-west-1", "aws-iso-e"),
        ("eusc-de-east-1", "aws-eusc"),
    ] {
        assert_eq!(
            partition(region).map(|(name, _, _)| name),
            Some(expected),
            "{region}"
        );
    }
    assert_eq!(partition("unknown-place-1"), None);
}

#[test]
fn arn_in_unrecognised_region_fails_scope_validation_even_with_aws_partition() -> TestResult {
    let account = AccountId::parse("123456789012")?;
    let known = RegionId::parse("us-east-1")?;
    let unknown = RegionId::parse("unknown-place-1")?;
    let known_scope = IdentityContext {
        account: &account,
        region: &known,
    };
    let unknown_scope = IdentityContext {
        account: &account,
        region: &unknown,
    };
    validate_scope(
        &parse("arn:aws:sqs:us-east-1:123456789012:Queue")?,
        &known_scope,
        true,
    )?;
    let arn = parse("arn:aws:sqs:unknown-place-1:123456789012:Queue")?;
    assert!(validate_scope(&arn, &unknown_scope, true).is_err());
    assert!(validate_scope(&arn, &unknown_scope, false).is_err());
    Ok(())
}

proptest::proptest! {
    #[test]
    fn customer_owned_arns_are_never_provider_catalog_entries(
        account in "[0-9]{12}",
        id in "[A-Za-z0-9_-]{1,256}",
        (partition, region_name) in proptest::sample::select(vec![
            ("aws", "us-east-1"), ("aws-cn", "cn-north-1"), ("aws-us-gov", "us-gov-west-1"),
        ]),
    ) {
        let region = RegionId::parse(region_name)?;
        for (service, prefix) in [
            ("guardduty", "detection-rule/custom/"),
            ("billingconductor", "pricingplan/"),
        ] {
            let provider = format!("arn:{partition}:{service}::aws:{prefix}{id}");
            let owned = format!("arn:{partition}:{service}::{account}:{prefix}{id}");
            proptest::prop_assert!(is_aws_catalog_arn(&provider, service, &region));
            proptest::prop_assert!(!is_aws_catalog_arn(&owned, service, &region));
            let regional = format!("arn:{partition}:{service}:{region_name}:aws:{prefix}{id}");
            proptest::prop_assert!(!is_aws_catalog_arn(&regional, service, &region));
        }
        let provider = format!("arn:{partition}:sagemaker:{region_name}:aws:hub/SageMakerPublicHub");
        let owned = format!("arn:{partition}:sagemaker:{region_name}:{account}:hub/SageMakerPublicHub");
        proptest::prop_assert!(is_sagemaker_public_hub(&provider, &region));
        proptest::prop_assert!(!is_sagemaker_public_hub(&owned, &region));
        let near_miss = format!("{provider}{id}");
        proptest::prop_assert!(!is_sagemaker_public_hub(&near_miss, &region));
    }
}

#[test]
fn catalog_id_has_a_hard_length_bound() -> TestResult {
    let region = RegionId::parse("us-east-1")?;
    for n in [0, 1, 255, 256, 257] {
        let arn = format!(
            "arn:aws:billingconductor::aws:pricingplan/{}",
            "p".repeat(n)
        );
        assert_eq!(
            is_aws_catalog_arn(&arn, "billingconductor", &region),
            (1..=256).contains(&n)
        );
    }
    Ok(())
}
