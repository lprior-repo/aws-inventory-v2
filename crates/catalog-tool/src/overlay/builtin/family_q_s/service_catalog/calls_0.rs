use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListPortfolios",
        "PortfolioDetails",
        "ARN",
        Inventory::PAGE_NEXT_REGION,
    ),
    Inventory::key(
        "ListTagOptions",
        "TagOptionDetails",
        &["Id"],
        Inventory::PAGE_REGION,
    ),
    Inventory::key(
        "ListServiceActions",
        "ServiceActionSummaries",
        &["Id"],
        Inventory::PAGE_NEXT_REGION,
    ),
    Inventory::key(
        "ListProvisionedProductPlans",
        "ProvisionedProductPlans",
        &["PlanId"],
        Inventory::PAGE_NEXT_REGION,
    )
    .input(&[Input::Structure(
        "AccessLevelFilter",
        &[("Key", "Account"), ("Value", "self")],
    )]),
];
