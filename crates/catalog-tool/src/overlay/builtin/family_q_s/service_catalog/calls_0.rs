use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListPortfolios", "PortfolioDetails", "ARN").page_next(),
    key("ListTagOptions", "TagOptionDetails", &["Id"]).page(),
    key("ListServiceActions", "ServiceActionSummaries", &["Id"]).page_next(),
    key(
        "ListProvisionedProductPlans",
        "ProvisionedProductPlans",
        &["PlanId"],
    )
    .page_next()
    .input(&[Input::Structure(
        "AccessLevelFilter",
        &[("Key", "Account"), ("Value", "self")],
    )]),
];
