use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListRecordHistory",
            "Execution history entries may return operational parameters/status payloads; these are not account resource roots and need explicit record-content handling.",
        ),
        (
            "ScanProvisionedProducts",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProvisionedProducts, NextPageToken. Pinned request/ownership contract: Lists the provisioned products that are available (not terminated). To use additional filtering, see SearchProvisionedProducts .",
        ),
        (
            "SearchProducts",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProductViewSummaries, ProductViewAggregations, NextPageToken. Pinned request/ownership contract: Gets information about the products to which the caller has access.",
        ),
        (
            "SearchProductsAsAdmin",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProductViewDetails, NextPageToken. Pinned request/ownership contract: Gets information about the products for the specified portfolio or all products.",
        ),
        (
            "SearchProvisionedProducts",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProvisionedProducts, TotalResultsCount, NextPageToken. Pinned request/ownership contract: Gets information about the provisioned products that meet the specified criteria.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "ProvisionProduct",
            "RejectPortfolioShare",
            "TerminateProvisionedProduct",
            "UpdateConstraint",
            "UpdatePortfolio",
            "UpdatePortfolioShare",
            "UpdateProduct",
            "UpdateProvisionedProduct",
            "UpdateProvisionedProductProperties",
            "UpdateProvisioningArtifact",
            "UpdateServiceAction",
            "UpdateTagOption",
        ],
    )],
};
