use super::*;
use crate::inventory_seed::{
    FieldPath, StepId, load,
    model::{Selector, output_path},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;
const EC2: &str = "format = 1\nservice = 'ec2'\n[[step]]\nid = 'vpc'\noperation = 'CreateVpc'\nkind = 'AWS::EC2::VPC'\nidentity = 'Vpc.VpcId'\n[[step]]\nid = 'instance'\noperation = 'RunInstances'\nkind = ''\n[step.input]\nImageId = 'ami-example'\nMinCount = 1\nMaxCount = 1\nSecurityGroupIds = ['sg-first', 'sg-second']\nTagSpecifications = [{ResourceType = 'instance', Tags = [{Key = 'parent', Value = {from = 'vpc', path = 'Vpc.VpcId'}}]}]";

fn bytes() -> Result<Vec<u8>, std::io::Error> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
    )
}

fn state() -> Result<SeedState, SeedError> {
    Ok(SeedState::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        "aws".into(),
        1,
    ))
}

fn parent_output(step: &PreparedStep<'_>) -> Result<Record, SeedError> {
    let path = output_path(
        step.operation.service,
        step.operation.operation.output()?,
        &FieldPath::new(&["Vpc", "VpcId"])?,
    )?;
    let fields = path
        .iter()
        .map(|selector| match selector {
            Selector::Field(field) => Ok(*field),
            Selector::Name(_) | Selector::Index(_) => {
                Err(SeedError::Invalid("expected modeled response fields"))
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    sdk::input_record([(fields, Value::Text("vpc-observed".into()))])
}

fn input_record(
    step: &PreparedStep<'_>,
    state: &SeedState,
) -> Result<Record, Box<dyn std::error::Error>> {
    let inputs = step
        .inputs
        .iter()
        .map(|input| materialize_input(state, input))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(sdk::input_record(inputs)?)
}

#[test]
fn given_toml_lists_and_structures_when_prepared_then_sdk_input_preserves_modeled_fields_and_observed_binding()
-> TestResult {
    let bytes = bytes()?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let scenario = load(EC2)?;
    let models = SeedModels::load(&runtime, &scenario)?;
    let parent = models.steps.first().ok_or("missing parent")?;
    let mut state = state()?;
    record_output(
        &mut state,
        SeedOutput {
            step: StepId::new(0),
            resources: SeedResources::None,
            record: parent_output(parent)?,
        },
    )?;
    let step = models.steps.get(1).ok_or("missing instance")?;
    let record = input_record(step, &state)?;
    let path = output_path(
        step.operation.service,
        step.operation.operation.input()?,
        &FieldPath::new(&["TagSpecifications", "0", "Tags", "0", "Value"])?,
    )?;
    assert_eq!(text_path(record.root(), &path)?, "vpc-observed");
    let next_path = output_path(
        step.operation.service,
        step.operation.operation.input()?,
        &FieldPath::new(&["SecurityGroupIds"])?,
    )?;
    assert_eq!(
        value_path(record.root(), &next_path)?.to_value()?,
        Value::List(vec![
            Value::Text("sg-first".into()),
            Value::Text("sg-second".into()),
        ])
    );
    Ok(())
}

#[test]
fn given_toml_map_when_prepared_then_sdk_input_preserves_dynamic_attribute_names() -> TestResult {
    let bytes = bytes()?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let scenario = load(
        "format = 1\nservice = 'sns'\n[[step]]\nid = 'topic'\noperation = 'CreateTopic'\nkind = ''\n[step.input]\nName = 'seed'\nAttributes = {'seed-label:key' = 'display-seed'}",
    )?;
    let models = SeedModels::load(&runtime, &scenario)?;
    let step = models.steps.first().ok_or("missing topic")?;
    let record = input_record(step, &state()?)?;
    let mut path = output_path(
        step.operation.service,
        step.operation.operation.input()?,
        &FieldPath::new(&["Attributes"])?,
    )?;
    path.push(Selector::Name("seed-label:key".into()));
    assert_eq!(text_path(record.root(), &path)?, "display-seed");
    Ok(())
}

fn blob_input(encoded: &str) -> Result<(Record, Vec<Selector>), Box<dyn std::error::Error>> {
    let bytes = bytes()?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let document = format!(
        "format=1\nservice='translate'\n[[step]]\nid='import'\noperation='ImportTerminology'\nkind=''\n[step.input]\nName='inventory-blob'\nMergeStrategy='OVERWRITE'\nTerminologyData={{File='{encoded}',Format='CSV'}}"
    );
    let scenario = load(&document)?;
    let models = SeedModels::load(&runtime, &scenario)?;
    let step = models.steps.first().ok_or("missing import step")?;
    let path = output_path(
        step.operation.service,
        step.operation.operation.input()?,
        &FieldPath::new(&["TerminologyData", "File"])?,
    )?;
    Ok((input_record(step, &state()?)?, path))
}

#[test]
fn given_toml_blob_when_prepared_then_sdk_input_contains_decoded_bytes() -> TestResult {
    let (record, path) = blob_input("AP8=")?;
    assert_eq!(
        value_path(record.root(), &path)?.to_value()?,
        Value::Bytes(vec![0, 255])
    );
    Ok(())
}
