use super::super::construction::{Inventory, key, template};

pub(super) const CALLS: &[Inventory] = &[
    template(
        "ListConfigurationSets",
        "ConfigurationSets",
        "arn:{partition}:ses:{region}:{account}:configuration-set/{Name}",
        &["Name"],
    ),
    template(
        "ListIdentities",
        "Identities",
        "arn:{partition}:ses:{region}:{account}:identity/{$}",
        &["$"],
    ),
    key("ListReceiptRuleSets", "RuleSets", &["Name"]),
    template(
        "ListTemplates",
        "TemplatesMetadata",
        "arn:{partition}:ses:{region}:{account}:template/{Name}",
        &["Name"],
    ),
    key("ListReceiptFilters", "Filters", &["Name"]).none(),
    key(
        "ListCustomVerificationEmailTemplates",
        "CustomVerificationEmailTemplates",
        &["TemplateName"],
    ),
];
