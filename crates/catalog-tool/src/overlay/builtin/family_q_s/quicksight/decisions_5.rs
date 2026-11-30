use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[(
        DenyReason::Mutating,
        &[
            "UpdateSpacePermissions",
            "UpdateSpaceResources",
            "UpdateTemplate",
            "UpdateTemplateAlias",
            "UpdateTemplatePermissions",
            "UpdateTheme",
            "UpdateThemeAlias",
            "UpdateThemePermissions",
            "UpdateTopic",
            "UpdateTopicPermissions",
            "UpdateTopicPermissionsV2",
            "UpdateTopicRefreshSchedule",
            "UpdateTopicV2",
            "UpdateUser",
            "UpdateUserCustomPermission",
            "UpdateVPCConnection",
        ],
    )],
};
