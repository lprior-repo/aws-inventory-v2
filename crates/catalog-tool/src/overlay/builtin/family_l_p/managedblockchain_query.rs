use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[Group::deny(
    &[
        "BatchGetTokenBalance",
        "GetAssetContract",
        "GetTokenBalance",
        "GetTransaction",
        "ListAssetContracts",
        "ListFilteredTransactionEvents",
        "ListTokenBalances",
        "ListTransactionEvents",
        "ListTransactions",
    ],
    DenyReason::Paid,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("managedblockchain-query", GROUPS, &[])
}
