use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetConfiguration",
            "Required selectors ConfigurationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Id, ManagerArn, ConfigurationDefinitionId, Type, TypeVersion, Account, Region, CreatedAt, LastModifiedAt, StatusSummaries, Parameters. Pinned purpose: Returns details about the specified configuration.",
        ),
        (
            "GetConfigurationManager",
            "Required selectors ManagerArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ManagerArn, Description, Name, CreatedAt, LastModifiedAt, StatusSummaries, ConfigurationDefinitions, Tags. Pinned purpose: Returns a configuration manager.",
        ),
        (
            "GetServiceSettings",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ServiceSettings. Pinned request/ownership contract: Returns settings configured for Quick Setup in the requesting Amazon Web Services account and Amazon Web Services Region.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Returns tags assigned to the resource.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CreateConfigurationManager",
                "DeleteConfigurationManager",
                "TagResource",
                "UntagResource",
                "UpdateConfigurationDefinition",
                "UpdateConfigurationManager",
                "UpdateServiceSettings",
            ],
        ),
        (
            DenyReason::Secret,
            &["ListConfigurationManagers", "ListConfigurations"],
        ),
        (DenyReason::ReferenceData, &["ListQuickSetupTypes"]),
    ],
};
