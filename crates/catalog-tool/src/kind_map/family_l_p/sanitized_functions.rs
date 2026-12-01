use crate::kind_map::source::operation;
use crate::kind_map::{
    CfnMapping, MappingSource, OperationMapping, RelationMapping, RelationPath, RelationSource,
    RelationTarget,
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
    relations: &[
        RelationMapping {
            source_kind: "AWS::ApiOnly::LambdaFunctionEventInvokeConfig",
            source: RelationSource::SelectedOutput(RelationPath::Fields("FunctionArn")),
            target_kind: "AWS::Lambda::Function",
            target: RelationTarget::SelectedOutput(RelationPath::Fields("FunctionArn")),
            relation: "CONFIGURES",
            scope: "account_region",
            guard: None,
        },
        RelationMapping {
            source_kind: "AWS::ApiOnly::LambdaProvisionedConcurrencyConfig",
            source: RelationSource::SelectedOutput(RelationPath::Fields("FunctionArn")),
            target_kind: "AWS::Lambda::Function",
            target: RelationTarget::SelectedOutput(RelationPath::Fields("FunctionArn")),
            relation: "CONFIGURES",
            scope: "account_region",
            guard: None,
        },
    ],
    ..super::super::EMPTY
};
