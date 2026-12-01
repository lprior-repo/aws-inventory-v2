use crate::kind_map::source::operation;
use crate::kind_map::{
    CfnMapping, OperationMapping, RelationMapping, RelationPath, RelationSource, RelationTarget,
};

pub(super) const CFN: &[CfnMapping<'static>] =
    &[CfnMapping::canonical("AWS::IAM::InstanceProfile")];
pub(super) const OPERATIONS: &[OperationMapping<'static>] = &[
    operation("iam", "ListInstanceProfiles", "AWS::IAM::InstanceProfile"),
    operation("iam", "GetInstanceProfile", "AWS::IAM::InstanceProfile"),
    operation(
        "iam",
        "ListInstanceProfilesForRole",
        "AWS::IAM::InstanceProfile",
    ),
];
pub(super) const RELATIONS: &[RelationMapping<'static>] = &[RelationMapping {
    source_kind: "AWS::IAM::InstanceProfile",
    source: RelationSource::Request(RelationPath::Fields("RoleName")),
    target_kind: "AWS::IAM::Role",
    target: RelationTarget::SelectedOutput(RelationPath::Fields("RoleName")),
    relation: "HAS_ROLE",
    scope: "account",
    guard: None,
}];
