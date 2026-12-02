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
    Group::defer(
        &[
            "DescribeAgreement",
            "GetAgreementEntitlements",
            "GetAgreementTerms",
        ],
        "Expansion requires request context (agreementId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetAgreementCancellationRequest"],
        "Expansion requires request context (agreementCancellationRequestId, agreementId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetAgreementPaymentRequest"],
        "Expansion requires request context (paymentRequestId, agreementId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetBillingAdjustmentRequest"],
        "Expansion requires request context (agreementId, billingAdjustmentRequestId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "ListAgreementCancellationRequests",
            "ListAgreementPaymentRequests",
        ],
        "Expansion requires request context (partyType); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListAgreementCharges", "ListBillingAdjustmentRequests"],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["ListAgreementInvoiceLineItems"],
        "Expansion requires request context (agreementId, groupBy); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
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

const RESOURCES: &[Resource] = &[Resource {
    operation: "SearchAgreements",
    items: "agreementViewSummaries",
    id: Id::Key(&["agreementId"]),
    scope: Scope::Account,
    tokens: Some(("nextToken", "nextToken")),
    query: &[
        "agreementId",
        "agreementType",
        "status",
        "initialAgreementId",
        "endTimeBehaviorType",
    ],
    tags: None,
    bindings: &[],
    fixed: &[],
}];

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
