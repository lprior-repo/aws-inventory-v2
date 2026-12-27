use super::policy::{Group, Id, Resource};

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    defer("Financial records, account balances, and payment instrument details require a reviewed sensitive-data projection before inventory persistence.") => [
        BatchGetFinancialRecord, GetAccountBalance, GetFinancialRecord, GetPaymentInstrument,
        ListFinancialRecords,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(Account "ListPaymentInstruments", "paymentInstrumentSummaries", Id::Arn("arn"), LowerNext,
    &["id", "paymentMethod", "status", "createdAt", "updatedAt"]),
];

define_overlay!("payments", GROUPS, RESOURCES);
