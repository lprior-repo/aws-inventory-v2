use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeProduct",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProductViewSummary, ProvisioningArtifacts, Budgets, LaunchPaths. Pinned request/ownership contract: Gets information about the specified product. Running this operation with administrator access results in a failure. DescribeProductAsAdmin should be used instead.",
        ),
        (
            "DescribeProductAsAdmin",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProductViewDetail, ProvisioningArtifactSummaries, Tags, TagOptions, Budgets. Pinned request/ownership contract: Gets information about the specified product. This operation is run with administrator access.",
        ),
        (
            "DescribeProvisionedProduct",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProvisionedProductDetail, CloudWatchDashboards. Pinned request/ownership contract: Gets information about the specified provisioned product.",
        ),
        (
            "DescribeProvisioningArtifact",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProvisioningArtifactDetail, Info, Status, ProvisioningArtifactParameters. Pinned request/ownership contract: Gets information about the specified provisioning artifact (also known as a version) for the specified product.",
        ),
        (
            "DescribeProvisioningParameters",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProvisioningArtifactParameters, ConstraintSummaries, UsageInstructions, TagOptions, ProvisioningArtifactPreferences, ProvisioningArtifactOutputs, ProvisioningArtifactOutputKeys. Pinned request/ownership contract: Gets information about the configuration required to provision the specified product using the specified provisioning artifact. If the output contains a TagOption key with an empty list of values, there is a TagOption conflict for that key. The end user cannot take action to fix the conflict, and launch is not blocked. In subsequent calls to ProvisionProduct , do not include conflicted TagOption keys as tags, or this causes the error \"Parameter v",
        ),
        (
            "GetAWSOrganizationsAccessStatus",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AccessStatus. Pinned request/ownership contract: Get the Access Status for Organizations portfolio share feature. This API can only be called by the management account in the organization or by a delegated admin.",
        ),
        (
            "ListAcceptedPortfolioShares",
            "Returned portfolios are shared by another provider account. They are acceptance associations, not caller ownership of the provider Portfolio ARN; need recipient/provider association identity.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AcceptPortfolioShare",
                "AssociateBudgetWithResource",
                "AssociatePrincipalWithPortfolio",
                "AssociateProductWithPortfolio",
                "AssociateServiceActionWithProvisioningArtifact",
                "AssociateTagOptionWithResource",
                "BatchAssociateServiceActionWithProvisioningArtifact",
                "BatchDisassociateServiceActionFromProvisioningArtifact",
                "CopyProduct",
                "CreateConstraint",
                "CreatePortfolio",
                "CreatePortfolioShare",
                "CreateProduct",
                "CreateProvisionedProductPlan",
                "CreateProvisioningArtifact",
                "CreateServiceAction",
                "CreateTagOption",
                "DeleteConstraint",
                "DeletePortfolio",
                "DeletePortfolioShare",
                "DeleteProduct",
                "DeleteProvisionedProductPlan",
                "DeleteProvisioningArtifact",
                "DeleteServiceAction",
                "DeleteTagOption",
                "DisableAWSOrganizationsAccess",
                "DisassociateBudgetFromResource",
                "DisassociatePrincipalFromPortfolio",
                "DisassociateProductFromPortfolio",
                "DisassociateServiceActionFromProvisioningArtifact",
                "DisassociateTagOptionFromResource",
                "EnableAWSOrganizationsAccess",
                "ExecuteProvisionedProductPlan",
                "ExecuteProvisionedProductServiceAction",
                "ImportAsProvisionedProduct",
            ],
        ),
        (DenyReason::Secret, &["GetProvisionedProductOutputs"]),
    ],
};
