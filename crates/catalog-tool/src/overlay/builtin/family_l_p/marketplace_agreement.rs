use super::super::{name, path};
use super::policy::{Group, Id, Resource, compile};
use crate::classes::DenyReason;
use crate::overlay::{ExecutionBranch, FixedValue, NameError, Scope, ServiceOverlay};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AcceptAgreementCancellationRequest",
            "AcceptAgreementPaymentRequest",
            "AcceptAgreementRequest",
            "BatchCreateBillingAdjustmentRequest",
            "CancelAgreement",
            "CancelAgreementCancellationRequest",
            "CancelAgreementPaymentRequest",
            "CreateAgreementRequest",
            "RejectAgreementCancellationRequest",
            "RejectAgreementPaymentRequest",
            "SendAgreementCancellationRequest",
            "SendAgreementPaymentRequest",
            "UpdatePurchaseOrders",
            "AcceptAgreementApproval",
            "CancelAgreementRequest",
            "RejectAgreementApproval",
            "StartAgreementApprovals",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &[
            "DescribeAgreement",
            "GetAgreementEntitlements",
            "GetAgreementTerms",
        ],
        "agreementId",
    ),
    Group::context(
        &["GetAgreementCancellationRequest"],
        "agreementCancellationRequestId, agreementId",
    ),
    Group::context(
        &["GetAgreementPaymentRequest"],
        "paymentRequestId, agreementId",
    ),
    Group::context(
        &["GetBillingAdjustmentRequest"],
        "agreementId, billingAdjustmentRequestId",
    ),
    Group::context(
        &[
            "ListAgreementCancellationRequests",
            "ListAgreementPaymentRequests",
        ],
        "partyType",
    ),
    Group::summary(&["ListAgreementCharges", "ListBillingAdjustmentRequests"]),
    Group::context(&["ListAgreementInvoiceLineItems"], "agreementId, groupBy"),
    Group::defer(
        &[
            "GetAgreementApproval",
            "GetAgreementContacts",
            "GetAgreementRequest",
            "GetAgreementRequestApprovalPlans",
            "GetAgreementRequestTerms",
        ],
        "Requires agreement/request identifiers not produced by the reviewed SearchAgreements inventory binding; contact and request data remain unapproved.",
    ),
    Group::defer(
        &["ListAgreementApprovals", "ListAgreementRequests"],
        "Requires partyType and agreement-request context not supplied by a reviewed inventory root; no complete resource identity contract is approved.",
    ),
];

const RESOURCES: &[Resource] = &[Resource::account_inventory(
    "SearchAgreements",
    "agreementViewSummaries",
    Id::Key(&["agreementId"]),
    Some(("nextToken", "nextToken")),
    &[
        "agreementId",
        "agreementType",
        "status",
        "initialAgreementId",
        "endTimeBehaviorType",
    ],
    None,
)];

fn filter(key: &str, value: &str) -> Result<FixedValue, NameError> {
    FixedValue::structure([
        ("name", FixedValue::String(key.to_owned())),
        ("values", FixedValue::Strings(vec![value.to_owned()])),
    ])
}

fn party_branch(party: &str) -> Result<ExecutionBranch, NameError> {
    let filters = FixedValue::list([
        filter("AgreementType", "PurchaseAgreement")?,
        filter("PartyType", party)?,
    ]);
    Ok(ExecutionBranch {
        discriminator: party.to_ascii_lowercase(),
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
    operation.branches = vec![party_branch("Proposer")?, party_branch("Acceptor")?];
    Ok(overlay)
}
