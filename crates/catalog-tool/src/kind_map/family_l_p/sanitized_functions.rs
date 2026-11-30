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
        OperationMapping {
            service: "lambda",
            operation: "ListFunctions",
            kind: "AWS::Lambda::Function",
        },
        OperationMapping {
            service: "lambda",
            operation: "GetFunctionConfiguration",
            kind: "AWS::Lambda::Function",
        },
        OperationMapping {
            service: "lambda",
            operation: "ListAliases",
            kind: "AWS::Lambda::Alias",
        },
        OperationMapping {
            service: "lambda",
            operation: "ListFunctionUrlConfigs",
            kind: "AWS::Lambda::Url",
        },
        OperationMapping {
            service: "lambda",
            operation: "ListFunctionEventInvokeConfigs",
            kind: "AWS::ApiOnly::LambdaFunctionEventInvokeConfig",
        },
        OperationMapping {
            service: "lambda",
            operation: "ListProvisionedConcurrencyConfigs",
            kind: "AWS::ApiOnly::LambdaProvisionedConcurrencyConfig",
        },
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
