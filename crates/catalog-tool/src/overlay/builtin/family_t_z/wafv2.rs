use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "wafv2",
        Vec::new(),
        &[
            (
                "AssociateWebACL CreateAPIKey CreateIPSet CreateRegexPatternSet CreateRuleGroup CreateWebACL DeleteAPIKey DeleteFirewallManagerRuleGroups DeleteIPSet DeleteLoggingConfiguration DeletePermissionPolicy DeleteRegexPatternSet DeleteRuleGroup DeleteWebACL DisassociateWebACL GenerateMobileSdkReleaseUrl PutLoggingConfiguration PutManagedRuleSetVersions PutPermissionPolicy TagResource UntagResource UpdateIPSet UpdateManagedRuleSetVersionExpiryDate UpdateRegexPatternSet UpdateRuleGroup UpdateWebACL",
                Policy::Mutating,
            ),
            (
                "DescribeAllManagedProducts DescribeManagedProductsByVendor DescribeManagedRuleGroup GetMobileSdkRelease ListAvailableManagedRuleGroups ListAvailableManagedRuleGroupVersions ListMobileSdkReleases",
                Policy::ReferenceData,
            ),
            ("GetDecryptedAPIKey ListAPIKeys", Policy::Secret),
            (
                "GetEvent GetEventActor GetRateBasedStatementManagedKeys GetRevenueStatistics GetRevenueStatisticsSummary GetRevenueStatisticsTimeSeries GetSampledRequests GetTopPathStatisticsByTraffic ListEventActors ListEvents ListEventsByWebACL ListSettlementRecords",
                Policy::Content,
            ),
            (
                "CheckCapacity GetIPSet GetLoggingConfiguration GetManagedRuleSet GetPermissionPolicy GetRegexPatternSet GetRuleGroup GetWebACL GetWebACLForResource ListIPSets ListLoggingConfigurations ListManagedRuleSets ListRegexPatternSets ListResourcesForWebACL ListRuleGroups ListTagsForResource ListWebACLs",
                Policy::Custom(
                    "Resource calls require both REGIONAL and CLOUDFRONT scope variants with different regional dispatch; one operation cannot currently emit both.",
                ),
            ),
        ],
    )
}
