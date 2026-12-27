use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "ListBillingViews",
        OperationOverlay {
            queryable: vec![path("arn")?],
            ..read(
                "billingViews",
                Identity::Arn(path("arn")?),
                Scope::Account,
                token("nextToken", "nextToken")?,
            )?
        },
    )])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateContract",
    "AssociateSourceViews",
    "CreateBillingView",
    "CreateContractualInvestmentAttestation",
    "DeleteBillingView",
    "DisassociateContract",
    "DisassociateSourceViews",
    "GetBillingPreferences",
    "GetBillingView",
    "GetContractInformation",
    "GetCreditAllocationHistory",
    "GetCredits",
    "GetEnterpriseSupportChargeSummary",
    "GetEnterpriseSupportContractDetails",
    "GetResourcePolicy",
    "ListBusinessSupportAccountCharges",
    "ListContractualInvestmentSummaries",
    "ListContractualInvestments",
    "ListEnterpriseSupportLinkedAccountCharges",
    "ListSourceViewsForBillingView",
    "ListTagsForResource",
    "RedeemCredits",
    "TagResource",
    "UntagResource",
    "UpdateBillingPreferences",
    "UpdateBillingView",
];

reviewed_deferrals! {
    "CancelContractualInvestmentAttestation" => Requires(&["attestationId", "contractArn", "reason"], "Cancels a contractual investment attestation. This operation is idempotent, so retrying is safe. You can cancel an attestation only while it is still pending (its isCancellable value is true )."),
    "ListBillingViewSegments" => Output("items", "Lists the segments of a billing view over a given time period. Each segment identifies the billing domain ( PRO_FORMA or BILLABLE ) and the account relationships that apply during its time range. If you don't provide an arn , the…"),
    "ListBusinessSupportSubscriptionHistory" => Output("subscriptionContracts", "Returns the history of Business Support subscription contracts across accounts."),
    "ListContracts" => Output("items", "Lists the private pricing contracts that your Amazon Web Services account is an eligible payer account of. This operation is read-only and paginated."),
    "ListContractualInvestmentAttestations" => Requires(&["contractArn"], "Lists the investment attestations submitted under a specific private pricing contract. Use this operation to track attestation status, including the terminal statuses DISBURSED , REJECTED , and CANCELLED . This operation is…"),
}
