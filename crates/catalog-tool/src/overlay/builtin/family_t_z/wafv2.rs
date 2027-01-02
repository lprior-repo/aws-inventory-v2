reviewed_service! {
    "wafv2", &[];
    Mutating => "AssociateWebACL CreateAPIKey CreateIPSet CreateRegexPatternSet CreateRuleGroup CreateWebACL DeleteAPIKey DeleteFirewallManagerRuleGroups DeleteIPSet DeleteLoggingConfiguration DeletePermissionPolicy DeleteRegexPatternSet DeleteRuleGroup DeleteWebACL DisassociateWebACL GenerateMobileSdkReleaseUrl PutLoggingConfiguration PutManagedRuleSetVersions PutPermissionPolicy TagResource UntagResource UpdateIPSet UpdateManagedRuleSetVersionExpiryDate UpdateRegexPatternSet UpdateRuleGroup UpdateWebACL";
    ReferenceData => "DescribeAllManagedProducts DescribeManagedProductsByVendor DescribeManagedRuleGroup GetMobileSdkRelease ListAvailableManagedRuleGroups ListAvailableManagedRuleGroupVersions ListMobileSdkReleases";
    Secret => "GetDecryptedAPIKey ListAPIKeys";
    Content => "GetEvent GetEventActor GetRateBasedStatementManagedKeys GetRevenueStatistics GetRevenueStatisticsSummary GetRevenueStatisticsTimeSeries GetSampledRequests GetTopPathStatisticsByTraffic ListEventActors ListEvents ListEventsByWebACL ListSettlementRecords";
    Custom("ListLoggingConfigurations already returns the full LoggingConfiguration, so GetLoggingConfiguration duplicates an enumerated record.") => "GetLoggingConfiguration";
    Custom("Resource calls require both REGIONAL and CLOUDFRONT scope variants with different regional dispatch; one operation cannot currently emit both.") => "CheckCapacity GetIPSet GetManagedRuleSet GetPermissionPolicy GetRegexPatternSet GetRuleGroup GetWebACL GetWebACLForResource ListIPSets ListManagedRuleSets ListRegexPatternSets ListResourcesForWebACL ListRuleGroups ListTagsForResource ListWebACLs";
}
