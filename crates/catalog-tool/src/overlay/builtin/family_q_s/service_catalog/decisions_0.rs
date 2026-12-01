use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeConstraint",
            "Required selectors Id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ConstraintDetail, ConstraintParameters, Status. Pinned purpose: Gets information about the specified constraint.",
        ),
        (
            "DescribeCopyProductStatus",
            "Required selectors CopyProductToken are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members CopyProductStatus, TargetProductId, StatusDetail. Pinned purpose: Gets the status of the specified copy product operation.",
        ),
        (
            "DescribePortfolio",
            "Required selectors Id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members PortfolioDetail, Tags, TagOptions, Budgets. Pinned purpose: Gets information about the specified portfolio. A delegated admin is authorized to invoke this command.",
        ),
        (
            "DescribePortfolioShareStatus",
            "Required selectors PortfolioShareToken are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members PortfolioShareToken, PortfolioId, OrganizationNodeValue, Status, ShareDetails. Pinned purpose: Gets the status of the specified portfolio share operation. This API can only be called by the management account in the organization or by a delegated admin.",
        ),
        (
            "DescribePortfolioShares",
            "Required selectors PortfolioId, Type are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members NextPageToken, PortfolioShareDetails. Pinned purpose: Returns a summary of each of the portfolio shares that were created for the specified portfolio. You can use this API to determine which accounts or organizational nodes this portfolio have been shared, whether the recipient entity has imported the s",
        ),
        (
            "DescribeProduct",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProductViewSummary, ProvisioningArtifacts, Budgets, LaunchPaths. Pinned request/ownership contract: Gets information about the specified product. Running this operation with administrator access results in a failure. DescribeProductAsAdmin should be used instead.",
        ),
        (
            "DescribeProductAsAdmin",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProductViewDetail, ProvisioningArtifactSummaries, Tags, TagOptions, Budgets. Pinned request/ownership contract: Gets information about the specified product. This operation is run with administrator access.",
        ),
        (
            "DescribeProductView",
            "Required selectors Id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ProductViewSummary, ProvisioningArtifacts. Pinned purpose: Gets information about the specified product.",
        ),
        (
            "DescribeProvisionedProduct",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ProvisionedProductDetail, CloudWatchDashboards. Pinned request/ownership contract: Gets information about the specified provisioned product.",
        ),
        (
            "DescribeProvisionedProductPlan",
            "Required selectors PlanId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ProvisionedProductPlanDetails, ResourceChanges, NextPageToken. Pinned purpose: Gets information about the resource changes for the specified plan.",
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
            "DescribeRecord",
            "Required selectors Id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members RecordDetail, RecordOutputs, NextPageToken. Pinned purpose: Gets information about the specified request operation. Use this operation after calling a request operation (for example, ProvisionProduct , TerminateProvisionedProduct , or UpdateProvisionedProduct ). If a provisioned product was transferred to a n",
        ),
        (
            "DescribeServiceAction",
            "Required selectors Id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ServiceActionDetail. Pinned purpose: Describes a self-service action.",
        ),
        (
            "DescribeServiceActionExecutionParameters",
            "Required selectors ProvisionedProductId, ServiceActionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ServiceActionParameters. Pinned purpose: Finds the default parameters for a specific self-service action on a specific provisioned product and returns a map of the results to the user.",
        ),
        (
            "DescribeTagOption",
            "Required selectors Id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members TagOptionDetail. Pinned purpose: Gets information about the specified TagOption.",
        ),
        (
            "GetAWSOrganizationsAccessStatus",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AccessStatus. Pinned request/ownership contract: Get the Access Status for Organizations portfolio share feature. This API can only be called by the management account in the organization or by a delegated admin.",
        ),
        (
            "ListAcceptedPortfolioShares",
            "Returned portfolios are shared by another provider account. They are acceptance associations, not caller ownership of the provider Portfolio ARN; need recipient/provider association identity.",
        ),
        (
            "ListBudgetsForResource",
            "Required selectors ResourceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Budgets, NextPageToken. Pinned purpose: Lists all the budgets associated to the specified resource.",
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
