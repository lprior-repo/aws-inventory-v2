use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::{CfnMapping, OperationMapping, RelationMapping};

pub(super) const CFN: &[CfnMapping<'static>] =
    &[CfnMapping::canonical("AWS::IAM::InstanceProfile")];
pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "iam" => {
        "ListInstanceProfiles" => "AWS::IAM::InstanceProfile",
        "GetInstanceProfile" => "AWS::IAM::InstanceProfile",
        "ListInstanceProfilesForRole" => "AWS::IAM::InstanceProfile",
    },
];
pub(super) const RELATIONS: &[RelationMapping<'static>] = relation_rows![request_account => "AWS::IAM::InstanceProfile" => "RoleName" => "AWS::IAM::Role" => "RoleName" => "HAS_ROLE",];
