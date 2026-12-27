use super::policy::{Id, Resource};

define_overlay! { "payments", &[
    inventory!(Account "ListPaymentInstruments", "paymentInstrumentSummaries", Id::Arn("arn"), LowerNext,
    &["id", "paymentMethod", "status", "createdAt", "updatedAt"]),
];
    defer("Financial records, account balances, and payment instrument details require a reviewed sensitive-data projection before inventory persistence.") => [
        BatchGetFinancialRecord, GetAccountBalance, GetFinancialRecord, GetPaymentInstrument,
        ListFinancialRecords,
    ],
}
