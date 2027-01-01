#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use catalog_tool::{
    classes::DenyList,
    overlay::{Origin, ServiceOverlay, generate::Generator},
};
use std::{collections::BTreeSet, path::PathBuf};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

const SAMPLE: [&str; 2] = ["ssm", "sts"];

fn source() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.local/aws-models")
}

fn assert_compiled_matches_rendered(services: &BTreeSet<String>) -> Result {
    let generator = Generator::read(&source(), |_| Ok(services.clone()))?;
    let deny = DenyList::builtin();
    let compiled = generator.compile(&deny)?;
    let generated = generator.generate(&deny)?;
    assert_eq!(compiled.len(), services.len());
    for policy in &compiled {
        let text = generated
            .files()
            .get(policy.service())
            .ok_or("generated file absent")?;
        let parsed = ServiceOverlay::parse(policy.service(), text, Origin::Generated)?;
        assert_eq!(
            &parsed,
            policy,
            "{} differs from its rendered file",
            policy.service()
        );
    }
    Ok(())
}

#[test]
fn given_sample_services_when_compiled_in_memory_then_policies_equal_parsed_generated_files()
-> Result {
    let services = SAMPLE.iter().map(|name| (*name).to_owned()).collect();
    assert_compiled_matches_rendered(&services)
}

#[test]
fn given_s3_control_when_compiled_in_memory_then_reviewed_routing_matches_rendered_file() -> Result
{
    assert_compiled_matches_rendered(&BTreeSet::from(["s3-control".to_owned()]))
}

#[test]
fn given_generated_policy_with_routing_override_when_parsed_then_it_is_rejected() -> Result {
    let text = r#"format = 1
reviewed = "2026-11-15"
reviewer = "generated"
[operation.ListBuckets]
class = "enumerate"
"#;
    let inner_text = text.replace(
        "class = \"enumerate\"",
        "class = \"enumerate\"\nrouting = \"Regional\"",
    );
    assert!(ServiceOverlay::parse("s3", &inner_text, Origin::Generated).is_err());
    Ok(())
}

#[test]
fn given_nondefault_routes_when_compiled_then_parsed_files_preserve_reviewed_routing() -> Result {
    use catalog_tool::overlay::{MemberPath, RequestRouting};

    let services = BTreeSet::from([
        "global-accelerator".to_owned(),
        "notifications".to_owned(),
        "s3".to_owned(),
        "s3-control".to_owned(),
        "timestream-write".to_owned(),
    ]);
    let generator = Generator::read(&source(), |_| Ok(services.clone()))?;
    let deny = DenyList::builtin();
    let compiled = generator.compile(&deny)?;
    let generated = generator.generate(&deny)?;
    for policy in &compiled {
        let text = generated
            .files()
            .get(policy.service())
            .ok_or("generated file absent")?;
        let parsed = ServiceOverlay::parse(policy.service(), text, Origin::Generated)?;
        assert_eq!(
            parsed,
            *policy,
            "{} differs from its rendered file",
            policy.service()
        );
    }
    let routing = |service: &str, operation: &str| {
        compiled
            .iter()
            .find(|policy| policy.service() == service)
            .and_then(|policy| policy.operations().get(operation))
            .map(|entry| &entry.routing)
    };
    assert_eq!(
        routing("global-accelerator", "ListAccelerators"),
        Some(&RequestRouting::FixedRegion {
            region: "us-west-2".to_owned()
        })
    );
    assert_eq!(routing("s3", "ListBuckets"), Some(&RequestRouting::S3));
    assert_eq!(
        routing("s3-control", "ListAccessPoints"),
        Some(&RequestRouting::S3Control)
    );
    assert_eq!(
        routing("notifications", "ListNotificationHubs"),
        Some(&RequestRouting::FixedRegion {
            region: "us-east-1".to_owned()
        })
    );
    assert_eq!(
        routing("s3-control", "ListAccessPointsForDirectoryBuckets"),
        Some(&RequestRouting::S3ExpressControl)
    );
    assert_eq!(
        routing("s3-control", "ListRegionalBuckets"),
        Some(&RequestRouting::S3Outposts)
    );
    assert_eq!(
        routing("s3-control", "ListMultiRegionAccessPoints"),
        Some(&RequestRouting::S3MultiRegionAccessPoint {
            region: "us-west-2".to_owned()
        })
    );
    assert!(matches!(
        routing("timestream-write", "ListDatabases"),
        Some(RequestRouting::Discovered { operation, endpoints_path, .. })
            if operation == "DescribeEndpoints" && endpoints_path == &MemberPath::new("Endpoints")?
    ));
    Ok(())
}

#[test]
#[ignore = "reads all pinned models; run the documented overlay-safety gate"]
fn given_all_pinned_models_when_compiled_in_memory_then_policies_equal_parsed_generated_files()
-> Result {
    let services = Generator::read(&source(), |values| Ok(values.keys().cloned().collect()))?
        .values()
        .keys()
        .cloned()
        .collect();
    assert_compiled_matches_rendered(&services)
}
