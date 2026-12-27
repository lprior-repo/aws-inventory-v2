use super::super::construction::{Input, Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[arn("ListSecrets", "SecretList", "ARN")
    .input(&[Input::Boolean("IncludePlannedDeletion", true)])
    .tags("Tags")];
