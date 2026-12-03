use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetApplication",
            "Requires one of ApplicationId, ApplicationArn or AppRegistryArn although no field is Smithy-required. ListApplications is the complete application root.",
        ),
        (
            "GetDatabase",
            "Requires one of DatabaseArn or ApplicationId+ComponentId+DatabaseId semantic alternatives. ListDatabases supplies summary inventory; no guessed empty request is executable.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists all tags on an SAP HANA application and/or database registered with AWS Systems Manager for SAP.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "DeleteResourcePermission",
                "DeregisterApplication",
                "PutResourcePermission",
                "RegisterApplication",
                "StartApplication",
                "StartApplicationRefresh",
                "StartConfigurationChecks",
                "StopApplication",
                "TagResource",
                "UntagResource",
                "UpdateApplicationSettings",
            ],
        ),
        (
            DenyReason::ReferenceData,
            &["ListConfigurationCheckDefinitions"],
        ),
    ],
};
