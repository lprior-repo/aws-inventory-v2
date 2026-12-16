use crate::kind_map::source::operation;
use crate::kind_map::{
    AdditionalEmissionMapping, CfnMapping, MappingSource, RelationMapping, RelationPath,
    RelationSource, RelationTarget,
};

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    cfn: &[
        CfnMapping::canonical("AWS::Lambda::Alias"),
        CfnMapping::canonical("AWS::Lambda::Url"),
    ],
    operations: &[
        operation("lambda", "ListFunctions", "AWS::Lambda::Function"),
        operation(
            "lambda",
            "GetFunctionConfiguration",
            "AWS::Lambda::Function",
        ),
        operation("lambda", "ListAliases", "AWS::Lambda::Alias"),
        operation("lambda", "ListFunctionUrlConfigs", "AWS::Lambda::Url"),
        operation(
            "lambda",
            "ListFunctionEventInvokeConfigs",
            "AWS::ApiOnly::LambdaFunctionEventInvokeConfig",
        ),
        operation(
            "lambda",
            "ListProvisionedConcurrencyConfigs",
            "AWS::ApiOnly::LambdaProvisionedConcurrencyConfig",
        ),
    ],
    additional_emissions: &[AdditionalEmissionMapping {
        service: "lambda",
        operation: "ListFunctions",
        emitter_key: "function_versions",
        kind: "AWS::Lambda::Version",
    }],
    relations: &[
        RelationMapping {
            source_kind: "AWS::Lambda::Function",
            source: RelationSource::SelectedOutput(RelationPath::Fields("Role")),
            target_kind: "AWS::IAM::Role",
            target: RelationTarget::SelectedOutput(RelationPath::Fields("Arn")),
            relation: "ASSUMES_ROLE",
            scope: "account",
            guard: None,
        },
        RelationMapping::selected_account_region(
            "AWS::Lambda::Version",
            "FunctionName",
            "AWS::Lambda::Function",
            "FunctionName",
            "VERSION_OF",
        ),
        RelationMapping::selected_account_region(
            "AWS::ApiOnly::LambdaFunctionEventInvokeConfig",
            "FunctionArn",
            "AWS::Lambda::Function",
            "FunctionArn",
            "CONFIGURES",
        ),
        RelationMapping::selected_account_region(
            "AWS::ApiOnly::LambdaProvisionedConcurrencyConfig",
            "FunctionArn",
            "AWS::Lambda::Function",
            "FunctionArn",
            "CONFIGURES",
        ),
    ],
    ..super::super::EMPTY
};
