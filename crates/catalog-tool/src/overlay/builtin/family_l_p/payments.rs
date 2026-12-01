use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
use crate::overlay::{NameError, OverlayClass, ServiceOverlay};

const GROUPS: &[Group] = &[Group {
    operations: &[
        "BatchGetFinancialRecord",
        "GetAccountBalance",
        "GetFinancialRecord",
        "GetPaymentInstrument",
        "ListFinancialRecords",
    ],
    class: OverlayClass::Defer,
    reason: Some(
        "Financial records, account balances, and payment instrument details require a reviewed sensitive-data projection before inventory persistence.",
    ),
}];

const RESOURCES: &[Resource] = &[Resource {
    operation: "ListPaymentInstruments",
    items: "paymentInstrumentSummaries",
    id: Id::Arn("arn"),
    scope: Scope::Account,
    tokens: Some(("nextToken", "nextToken")),
    query: &["id", "paymentMethod", "status", "createdAt", "updatedAt"],
    tags: None,
    bindings: &[],
    fixed: &[],
}];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("payments", GROUPS, RESOURCES)
}
