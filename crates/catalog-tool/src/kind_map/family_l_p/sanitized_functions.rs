use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::{AdditionalEmissionMapping, CfnMapping, MappingSource};

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    cfn: &[
        CfnMapping::canonical("AWS::Lambda::Alias"),
        CfnMapping::canonical("AWS::Lambda::Url"),
    ],
    operations: operation_rows![
        "lambda" => {
            "ListFunctions" => "AWS::Lambda::Function",
            "GetFunctionConfiguration" => "AWS::Lambda::Function",
            "ListAliases" => "AWS::Lambda::Alias",
            "ListFunctionUrlConfigs" => "AWS::Lambda::Url",
            "ListFunctionEventInvokeConfigs" => "AWS::ApiOnly::LambdaFunctionEventInvokeConfig",
            "ListProvisionedConcurrencyConfigs" => "AWS::ApiOnly::LambdaProvisionedConcurrencyConfig",
        },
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
