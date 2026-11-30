use crate::kind_map::source::operation;
use crate::kind_map::{CfnMapping, MappingSource};

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    cfn: &[CfnMapping::canonical("AWS::Lambda::Alias")],
    operations: &[
        operation("lambda", "ListFunctions", "AWS::Lambda::Function"),
        operation(
            "lambda",
            "GetFunctionConfiguration",
            "AWS::Lambda::Function",
        ),
        operation("lambda", "ListAliases", "AWS::Lambda::Alias"),
    ],
    ..super::super::EMPTY
};
