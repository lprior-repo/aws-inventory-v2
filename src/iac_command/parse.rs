use anyhow::{Context, Result, bail};
use inventory_assessment::iac::{
    cloudformation_resources::parse_template,
    pulumi_export::parse_pulumi_export,
    terraform_state::{TfInstanceKey, TfMode, parse_tf_state},
};
use serde_json::{Value, json};
use std::fmt::Display;

pub(super) const MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;

pub(super) fn validate_input_size(byte_len: usize, source: impl Display) -> Result<()> {
    let converted_len = u64::try_from(byte_len).unwrap_or(u64::MAX);
    if converted_len > MAX_INPUT_BYTES {
        bail!("{source} is larger than 64 MiB");
    }
    Ok(())
}

pub(super) fn render_report(report: &Value) -> Result<String> {
    let mut text = serde_json::to_string_pretty(report)?;
    text.push('\n');
    Ok(text)
}

pub(crate) fn cloudformation(bytes: &[u8]) -> Result<Value> {
    let declarations =
        parse_template(bytes).context("could not read the CloudFormation template")?;
    let resources = declarations
        .iter()
        .map(|declaration| {
            json!({
                "logical_id": declaration.logical_id.as_str(),
                "type": declaration.resource_type.as_str(),
                "physical_id": declaration.physical_id.as_ref().map(|id| id.as_str()),
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "source": "cloudformation",
        "resource_count": resources.len(),
        "resources": resources,
    }))
}

pub(crate) fn terraform(bytes: &[u8]) -> Result<Value> {
    let state = parse_tf_state(bytes).context("could not read the Terraform or OpenTofu state")?;
    let resources = state
        .resources()
        .iter()
        .map(|resource| {
            json!({
                "address": resource.address(),
                "type": resource.resource_type(),
                "provider": resource.provider(),
                "mode": match resource.mode() {
                    TfMode::Managed => "managed",
                    TfMode::DataSource => "data",
                },
                "instance_key": resource.instance_key().map(|key| match key {
                    TfInstanceKey::Index(index) => json!(index),
                    TfInstanceKey::Key(key_key) => json!(key_key),
                }),
                "id": resource.id(),
                "deposed": resource.deposed().map(|key| key.as_str()),
            })
        })
        .collect::<Vec<_>>();
    let managed = state
        .resources()
        .iter()
        .filter(|resource| resource.mode() == TfMode::Managed)
        .count();
    Ok(json!({
        "source": "terraform",
        "version": state.version(),
        "serial": state.serial(),
        "lineage": state.lineage(),
        "resource_count": resources.len(),
        "managed_count": managed,
        "resources": resources,
    }))
}

pub(crate) fn pulumi(bytes: &[u8]) -> Result<Value> {
    let export = parse_pulumi_export(bytes).context("could not read the Pulumi stack export")?;
    let resources = export
        .resources()
        .iter()
        .map(|resource| {
            json!({
                "urn": resource.urn().as_str(),
                "type": resource.resource_type(),
                "id": resource.id(),
                "provider": resource.provider().map(|provider| provider.as_str()),
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "source": "pulumi",
        "stack": export.stack().map(|stack| stack.as_str()),
        "resource_count": resources.len(),
        "declared_count": export.declarations().count(),
        "resources": resources,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::ensure;

    #[test]
    fn validate_input_size_accepts_up_to_limit_and_rejects_oversized() -> Result<()> {
        let limit = usize::try_from(MAX_INPUT_BYTES)?;
        validate_input_size(0, "empty.json")?;
        validate_input_size(limit.saturating_sub(1), "below.json")?;
        validate_input_size(limit, "exact.json")?;

        let error = match validate_input_size(limit.saturating_add(1), "oversized.json") {
            Ok(()) => bail!("oversized input was accepted"),
            Err(error) => error,
        };
        let message = error.to_string();
        ensure!(
            message.contains("oversized.json") && message.contains("larger than 64 MiB"),
            "unexpected error: {message}"
        );
        Ok(())
    }

    #[test]
    fn render_report_pretty_prints_json_with_trailing_newline() -> Result<()> {
        let value = json!({
            "source": "cloudformation",
            "resource_count": 1,
        });
        let rendered = render_report(&value)?;
        ensure!(rendered.ends_with('\n'), "missing trailing newline");
        ensure!(
            rendered.lines().count() > 1,
            "expected multi-line pretty JSON"
        );
        let parsed: Value = serde_json::from_str(&rendered)?;
        ensure!(parsed == value, "rendered report did not round-trip");
        Ok(())
    }

    #[test]
    fn cloudformation_lists_each_declared_resource() -> Result<()> {
        let template = br#"{
            "Resources": {
                "Bucket": {"Type": "AWS::S3::Bucket"},
                "Queue": {"Type": "AWS::SQS::Queue", "Properties": {"QueueName": "jobs"}}
            }
        }"#;
        let report = cloudformation(template)?;
        ensure!(
            report.get("source") == Some(&json!("cloudformation")),
            "{report}"
        );
        ensure!(report.get("resource_count") == Some(&json!(2)), "{report}");
        let types = report
            .get("resources")
            .and_then(Value::as_array)
            .context("resources")?
            .iter()
            .filter_map(|row| row.get("type").and_then(Value::as_str))
            .collect::<Vec<_>>();
        ensure!(types.contains(&"AWS::S3::Bucket"), "{report}");
        ensure!(types.contains(&"AWS::SQS::Queue"), "{report}");
        Ok(())
    }

    #[test]
    fn cloudformation_rejects_a_template_without_resources() -> Result<()> {
        ensure!(cloudformation(br#"{"Outputs": {}}"#).is_err());
        Ok(())
    }

    #[test]
    fn terraform_lists_managed_and_data_resources() -> Result<()> {
        let state = br#"{
            "version": 4,
            "terraform_version": "1.9.0",
            "serial": 7,
            "lineage": "3f1c1e1a-0000-4000-8000-000000000001",
            "outputs": {},
            "resources": [
                {
                    "mode": "managed",
                    "type": "aws_s3_bucket",
                    "name": "logs",
                    "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
                    "instances": [{"schema_version": 0, "attributes": {"id": "my-logs"}}]
                },
                {
                    "mode": "data",
                    "type": "aws_caller_identity",
                    "name": "current",
                    "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
                    "instances": [{"schema_version": 0, "attributes": {"id": "123456789012"}}]
                }
            ]
        }"#;
        let report = terraform(state)?;
        ensure!(
            report.get("source") == Some(&json!("terraform")),
            "{report}"
        );
        ensure!(report.get("resource_count") == Some(&json!(2)), "{report}");
        ensure!(report.get("managed_count") == Some(&json!(1)), "{report}");
        ensure!(report.get("serial") == Some(&json!(7)), "{report}");
        let addresses = report
            .get("resources")
            .and_then(Value::as_array)
            .context("resources")?
            .iter()
            .filter_map(|row| row.get("address").and_then(Value::as_str))
            .collect::<Vec<_>>();
        ensure!(addresses.contains(&"aws_s3_bucket.logs"), "{report}");
        Ok(())
    }

    #[test]
    fn terraform_preserves_indexed_and_keyed_instance_keys() -> Result<()> {
        let state = br#"{
            "version": 4,
            "serial": 8,
            "lineage": "L",
            "resources": [
                {
                    "mode": "managed",
                    "type": "aws_bucket",
                    "name": "managed",
                    "provider": "hashicorp/aws",
                    "instances": [{"index_key": 0, "attributes": {"id": "managed-id"}}]
                },
                {
                    "mode": "data",
                    "type": "aws_bucket",
                    "name": "lookup",
                    "provider": "hashicorp/aws",
                    "instances": [{"index_key": "west", "attributes": {"id": "data-id"}}]
                }
            ]
        }"#;
        let report = terraform(state)?;
        let resources = report
            .get("resources")
            .and_then(Value::as_array)
            .context("resources")?;
        let first = resources.first().context("first resource")?;
        let second = resources.get(1).context("second resource")?;
        ensure!(first.get("mode") == Some(&json!("managed")), "{first}");
        ensure!(first.get("instance_key") == Some(&json!(0)), "{first}");
        ensure!(second.get("mode") == Some(&json!("data")), "{second}");
        ensure!(
            second.get("instance_key") == Some(&json!("west")),
            "{second}"
        );
        Ok(())
    }

    #[test]
    fn terraform_rejects_text_that_is_not_state() -> Result<()> {
        ensure!(terraform(b"not json").is_err());
        Ok(())
    }

    #[test]
    fn pulumi_lists_each_stack_resource() -> Result<()> {
        let export = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","custom":true,"provider":"urn:pulumi:dev::proj::pulumi:providers:aws::west::provider-id","id":"bucket-1"}]}}"#;
        let report = pulumi(export)?;
        ensure!(report.get("source") == Some(&json!("pulumi")), "{report}");
        ensure!(report.get("resource_count") == Some(&json!(1)), "{report}");
        let first = report
            .get("resources")
            .and_then(Value::as_array)
            .and_then(|rows| rows.first())
            .context("first pulumi resource")?;
        ensure!(first.get("id") == Some(&json!("bucket-1")), "{report}");
        ensure!(
            first.get("type") == Some(&json!("aws:s3/bucket:Bucket")),
            "{report}"
        );
        Ok(())
    }

    #[test]
    fn pulumi_rejects_text_that_is_not_an_export() -> Result<()> {
        ensure!(pulumi(b"{}").is_err());
        Ok(())
    }
}
