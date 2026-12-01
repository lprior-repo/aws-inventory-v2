use crate::kind_map::source::operation;
use crate::kind_map::{CfnMapping, MappingSource, RelationMapping};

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
    relations: &[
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
