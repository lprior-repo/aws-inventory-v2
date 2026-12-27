use super::policy::{Group, Id, Resource, compile};
use crate::overlay::{NameError, ServiceOverlay};

const GROUPS: &[Group] = &[Group::defer(
    &[
        "BatchGetFinancialRecord",
        "GetAccountBalance",
        "GetFinancialRecord",
        "GetPaymentInstrument",
        "ListFinancialRecords",
    ],
    "Financial records, account balances, and payment instrument details require a reviewed sensitive-data projection before inventory persistence.",
)];

const RESOURCES: &[Resource] = &[Resource::account_inventory(
    "ListPaymentInstruments",
    "paymentInstrumentSummaries",
    Id::Arn("arn"),
    Some(("nextToken", "nextToken")),
    &["id", "paymentMethod", "status", "createdAt", "updatedAt"],
    None,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("payments", GROUPS, RESOURCES)
}
