use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] =
    &[
        Inventory::arn("ListSecrets", "SecretList", "ARN", Inventory::NEXT_REGION)
            .input(&[Input::Boolean("IncludePlannedDeletion", true)])
            .tags("Tags"),
    ];
