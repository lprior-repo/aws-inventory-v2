use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Paid) => [
        BatchGetTokenBalance, GetAssetContract, GetTokenBalance, GetTransaction, ListAssetContracts,
        ListFilteredTransactionEvents, ListTokenBalances, ListTransactionEvents, ListTransactions,
    ],
};

define_overlay!("managedblockchain-query", GROUPS, &[]);
