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
