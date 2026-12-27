use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[Inventory {
    operation: "ListSecrets",
    items: "SecretList",
    identity: ResourceIdentity::Arn("ARN"),
    input: &[Input::Boolean("IncludePlannedDeletion", true)],
    tags: Some("Tags"),
    ..Inventory::NEXT_REGION
}];
