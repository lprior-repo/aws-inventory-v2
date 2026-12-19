use super::*;

#[test]
fn provider_sources_support_builtin_custom_and_mixed_resources() {
    let parsed = parse_tf_state(
        br#"{
            "version": 4,
            "serial": 2,
            "lineage": "L",
            "resources": [
                {
                    "mode": "managed", "type": "aws_s3_bucket", "name": "bucket",
                    "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
                    "instances": [{"id": "bucket-1"}]
                },
                {
                    "mode": "managed", "type": "terraform_data", "name": "local",
                    "provider": "provider[\"terraform.io/builtin/terraform\"]",
                    "instances": [{"id": "local-1"}]
                },
                {
                    "mode": "managed", "type": "custom_widget", "name": "widget",
                    "provider": "provider[\"registry.example.com/acme/widget\"]",
                    "instances": [{"id": "widget-1"}]
                }
            ]
        }"#,
    );
    assert_eq!(
        parsed.as_ref().map(|state| {
            state
                .resources()
                .iter()
                .map(|resource| {
                    (
                        resource.address().as_str(),
                        resource.provider().as_str(),
                        resource.id().map(String::as_str),
                    )
                })
                .collect::<Vec<_>>()
        }),
        Ok(vec![
            (
                "aws_s3_bucket.bucket",
                "registry.terraform.io/hashicorp/aws",
                Some("bucket-1"),
            ),
            (
                "terraform_data.local",
                "terraform.io/builtin/terraform",
                Some("local-1"),
            ),
            (
                "custom_widget.widget",
                "registry.example.com/acme/widget",
                Some("widget-1"),
            ),
        ])
    );
}

#[test]
fn module_provider_name_and_index_do_not_shadow_provider_scope() {
    let captured = TfCapturedState::parse(
        br#"{"version":4,"serial":4,"lineage":"L","resources":[
            {"mode":"managed","type":"aws_s3_bucket","name":"bucket","module":"module.provider[\"west\"]","provider":"module.provider[\"west\"].provider[\"registry.terraform.io/hashicorp/aws\"].regional","instances":[{"id":"bucket-1"}]},
            {"mode":"managed","type":"aws_s3_bucket","name":"nested","module":"module.network.module.provider[\"east\"]","provider":"module.network.module.provider[\"east\"].provider[\"registry.opentofu.org/hashicorp/aws\"].regional","instances":[{"id":"bucket-2"}]}
        ]}"#,
    )
    .expect("module-scoped provider references parse");
    let state = captured.state();
    assert!(
        state.resources()[0].address() == "module.provider[\"west\"].aws_s3_bucket.bucket"
            && state.resources()[0].provider()
                == "module.provider[\"west\"].provider[\"registry.terraform.io/hashicorp/aws\"].regional"
            && state.resources()[1].address()
                == "module.network.module.provider[\"east\"].aws_s3_bucket.nested"
            && state.resources()[1].provider()
                == "module.network.module.provider[\"east\"].provider[\"registry.opentofu.org/hashicorp/aws\"].regional"
    );
    assert!(matches!(
        captured.lookup_resource("module.provider[\"west\"].aws_s3_bucket.bucket"),
        TfResourceLookup::Managed(resource)
            if resource.provider() == "module.provider[\"west\"].provider[\"registry.terraform.io/hashicorp/aws\"].regional"
                && resource.id().map(String::as_str) == Some("bucket-1")
    ));
    assert!(matches!(
        captured.lookup_resource("module.network.module.provider[\"east\"].aws_s3_bucket.nested"),
        TfResourceLookup::Managed(resource)
            if resource.provider() == "module.network.module.provider[\"east\"].provider[\"registry.opentofu.org/hashicorp/aws\"].regional"
                && resource.id().map(String::as_str) == Some("bucket-2")
    ));
}

#[test]
fn module_scoped_provider_addresses_preserve_scope_and_alias() {
    let parsed = parse_tf_state(
        br#"{
            "version": 4,
            "serial": 4,
            "lineage": "L",
            "resources": [{
                "mode": "managed", "type": "aws_s3_bucket", "name": "bucket",
                "provider": "module.child.provider[\"registry.terraform.io/hashicorp/aws\"].west",
                "instances": [{"id": "bucket-1"}]
            }]
        }"#,
    );
    assert!(matches!(
        parsed,
        Ok(state) if state.resources()[0].provider() == "module.child.provider[\"registry.terraform.io/hashicorp/aws\"].west"
    ));
}

#[test]
fn root_and_module_scoped_provider_addresses_do_not_collide() {
    let parsed = parse_tf_state(
        br#"{
            "version": 4,
            "serial": 5,
            "lineage": "L",
            "resources": [
                {
                    "mode": "managed", "type": "aws_item", "name": "root",
                    "provider": "provider[\"module.child.registry.terraform.io/hashicorp/aws\"]",
                    "instances": [{"id": "root-1"}]
                },
                {
                    "mode": "managed", "type": "aws_item", "name": "scoped",
                    "provider": "module.child.provider[\"registry.terraform.io/hashicorp/aws\"].west",
                    "instances": [{"id": "scoped-1"}]
                }
            ]
        }"#,
    );
    assert!(matches!(
        parsed,
        Ok(state)
            if state.resources()[0].provider() == "module.child.registry.terraform.io/hashicorp/aws"
                && state.resources()[1].provider() == "module.child.provider[\"registry.terraform.io/hashicorp/aws\"].west"
                && state.resources()[0].provider() != state.resources()[1].provider()
    ));
}

#[test]
fn provider_aliases_preserve_registry_authority_and_short_inputs() {
    let parsed = parse_tf_state(
        br#"{
            "version": 4,
            "serial": 1,
            "lineage": "L",
            "resources": [
                {
                    "mode": "managed", "type": "aws_s3_bucket", "name": "primary",
                    "provider": "provider[\"registry.terraform.io/hashicorp/aws\"].west",
                    "instances": [{"id": "b-1"}]
                },
                {
                    "mode": "data", "type": "aws_s3_bucket", "name": "secondary",
                    "provider": "provider[\"registry.opentofu.org/hashicorp/aws\"].east",
                    "instances": [{"id": "b-2"}]
                },
                {
                    "mode": "managed", "type": "aws_s3_bucket", "name": "plain",
                    "provider": "hashicorp/aws.west", "instances": [{"id": "b-3"}]
                }
            ]
        }"#,
    );
    let state = parsed.expect("mixed provider sources parse");
    assert!(
        state
            .resources()
            .iter()
            .map(|resource| {
                (
                    resource.address().as_str(),
                    resource.provider().as_str(),
                    resource.mode(),
                )
            })
            .eq([
                (
                    "aws_s3_bucket.primary",
                    "registry.terraform.io/hashicorp/aws.west",
                    TfMode::Managed,
                ),
                (
                    "data.aws_s3_bucket.secondary",
                    "registry.opentofu.org/hashicorp/aws.east",
                    TfMode::DataSource,
                ),
                ("aws_s3_bucket.plain", "hashicorp/aws.west", TfMode::Managed),
            ])
    );
}
