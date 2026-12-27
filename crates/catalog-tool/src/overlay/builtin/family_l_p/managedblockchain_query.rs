use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[Group::deny(
    ops![
        BatchGetTokenBalance,
        GetAssetContract,
        GetTokenBalance,
        GetTransaction,
        ListAssetContracts,
        ListFilteredTransactionEvents,
        ListTokenBalances,
        ListTransactionEvents,
        ListTransactions
    ],
    DenyReason::Paid,
)];

define_overlay!("managedblockchain-query", GROUPS, &[]);
