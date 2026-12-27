use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::operation;
use crate::kind_map::{AdditionalEmissionMapping, CfnMapping, MappingSource};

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
    relations: relation_rows![
        selected_account => "AWS::Lambda::Function" => "Role" => "AWS::IAM::Role" => "Arn" => "ASSUMES_ROLE",
        selected_account_region => "AWS::Lambda::Version" => "FunctionName" => "AWS::Lambda::Function" => "FunctionName" => "VERSION_OF",
        selected_account_region => "AWS::ApiOnly::LambdaFunctionEventInvokeConfig" => "FunctionArn" => "AWS::Lambda::Function" => "FunctionArn" => "CONFIGURES",
        selected_account_region => "AWS::ApiOnly::LambdaProvisionedConcurrencyConfig" => "FunctionArn" => "AWS::Lambda::Function" => "FunctionArn" => "CONFIGURES",
    ],
    ..super::super::EMPTY
};
