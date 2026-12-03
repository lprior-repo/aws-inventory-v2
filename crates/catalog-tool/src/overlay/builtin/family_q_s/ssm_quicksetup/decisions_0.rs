use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "GetServiceSettings",
        "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ServiceSettings. Pinned request/ownership contract: Returns settings configured for Quick Setup in the requesting Amazon Web Services account and Amazon Web Services Region.",
    )],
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
