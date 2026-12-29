use super::super::{name, path};
use super::policy::{Group, Id, Resource, compile};
use crate::classes::DenyReason;
use crate::overlay::{ExecutionBranch, FixedValue, NameError, Scope, ServiceOverlay};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AcceptAgreementCancellationRequest, AcceptAgreementPaymentRequest, AcceptAgreementRequest,
        BatchCreateBillingAdjustmentRequest, CancelAgreement, CancelAgreementCancellationRequest,
        CancelAgreementPaymentRequest, CreateAgreementRequest, RejectAgreementCancellationRequest,
        RejectAgreementPaymentRequest, SendAgreementCancellationRequest,
        SendAgreementPaymentRequest, UpdatePurchaseOrders, AcceptAgreementApproval,
        CancelAgreementRequest, RejectAgreementApproval, StartAgreementApprovals,
    ],
    context("agreementId") => [DescribeAgreement, GetAgreementEntitlements, GetAgreementTerms],
    context("agreementCancellationRequestId, agreementId") => [GetAgreementCancellationRequest],
    context("paymentRequestId, agreementId") => [GetAgreementPaymentRequest],
    context("agreementId, billingAdjustmentRequestId") => [GetBillingAdjustmentRequest],
    context("partyType") => [ListAgreementCancellationRequests, ListAgreementPaymentRequests],
    summary => [ListAgreementCharges, ListBillingAdjustmentRequests],
    context("agreementId, groupBy") => [ListAgreementInvoiceLineItems],
    defer("Requires agreement/request identifiers not produced by the reviewed SearchAgreements inventory binding; contact and request data remain unapproved.") => [
        GetAgreementApproval, GetAgreementContacts, GetAgreementRequest,
        GetAgreementRequestApprovalPlans, GetAgreementRequestTerms,
    ],
    defer("Requires partyType and agreement-request context not supplied by a reviewed inventory root; no complete resource identity contract is approved.") => [
        ListAgreementApprovals, ListAgreementRequests,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(Account "SearchAgreements", "agreementViewSummaries", Id::Key(&["agreementId"]), LowerNext,
    &["agreementId", "agreementType", "status", "initialAgreementId", "endTimeBehaviorType"]),
];

fn filter(key: &str, value: &str) -> Result<FixedValue, NameError> {
    FixedValue::structure([
        ("name", FixedValue::String(key.to_owned())),
        ("values", FixedValue::Strings(vec![value.to_owned()])),
    ])
}

fn party_branch(agreement_type: &str, party: &str) -> Result<ExecutionBranch, NameError> {
    let filters = FixedValue::list([
        filter("AgreementType", agreement_type)?,
        filter("PartyType", party)?,
    ]);
    Ok(ExecutionBranch {
        discriminator: format!(
            "{}-{}",
            agreement_type.to_ascii_lowercase(),
            party.to_ascii_lowercase()
        ),
        fixed: [(path("filters")?, filters)].into_iter().collect(),
        bind: Default::default(),
        emission: None,
        row_policy: None,
        scope: Scope::Account,
        request_region: None,
    })
}

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut overlay = compile("marketplace-agreement", GROUPS, RESOURCES)?;
    let operation = overlay
        .operations
        .get_mut(&name("SearchAgreements")?)
        .ok_or_else(|| NameError {
            value: "SearchAgreements".to_owned(),
        })?;
    operation.branches = ["PurchaseAgreement", "PrincipalPurchaseAgreement"]
        .into_iter()
        .flat_map(|agreement_type| {
            ["Proposer", "Acceptor"]
                .into_iter()
                .map(move |party| (agreement_type, party))
        })
        .map(|(agreement_type, party)| party_branch(agreement_type, party))
        .collect::<Result<_, _>>()?;
    Ok(overlay)
}
