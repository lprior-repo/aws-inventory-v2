use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListConfigurationSets",
        items: "ConfigurationSets",
        identity: ResourceIdentity::Template(
            "arn:{partition}:ses:{region}:{account}:configuration-set/{Name}",
            &["Name"],
        ),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListIdentities",
        items: "Identities",
        identity: ResourceIdentity::Template(
            "arn:{partition}:ses:{region}:{account}:identity/{$}",
            &["$"],
        ),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListReceiptRuleSets",
        items: "RuleSets",
        identity: ResourceIdentity::Key(&["Name"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListTemplates",
        items: "TemplatesMetadata",
        identity: ResourceIdentity::Template(
            "arn:{partition}:ses:{region}:{account}:template/{Name}",
            &["Name"],
        ),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListReceiptFilters",
        items: "Filters",
        identity: ResourceIdentity::Key(&["Name"]),
        ..Inventory::NONE_REGION
    },
    Inventory {
        operation: "ListCustomVerificationEmailTemplates",
        items: "CustomVerificationEmailTemplates",
        identity: ResourceIdentity::Key(&["TemplateName"]),
        ..Inventory::NEXT_REGION
    },
];
