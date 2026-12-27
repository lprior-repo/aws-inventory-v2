use crate::classes::DenyReason;

define_overlay! { "managedblockchain-query";
    deny(DenyReason::Paid) => [
        BatchGetTokenBalance, GetAssetContract, GetTokenBalance, GetTransaction, ListAssetContracts,
        ListFilteredTransactionEvents, ListTokenBalances, ListTransactionEvents, ListTransactions,
    ],
}
