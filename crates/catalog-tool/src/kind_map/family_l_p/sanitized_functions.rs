use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::{AdditionalEmissionMapping, MappingSource};

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    cfn: crate::kind_map::source::canonical_rows![
        Lambda => [Alias, Url],
    ],
    operations: operation_rows![
        "lambda" => {
            Lambda::Function => [ListFunctions, GetFunctionConfiguration],
            Lambda::Alias => [ListAliases],
            Lambda::Url => [ListFunctionUrlConfigs],
            ApiOnly::LambdaFunctionEventInvokeConfig => [ListFunctionEventInvokeConfigs],
            ApiOnly::LambdaProvisionedConcurrencyConfig => [ListProvisionedConcurrencyConfigs],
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
