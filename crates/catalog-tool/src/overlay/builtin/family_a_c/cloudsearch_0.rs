use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "BuildSuggesters",
            &["DomainName"],
            "Indexes the search suggestions. For more information, see Configuring Suggesters in the Amazon CloudSearch Developer Guide .",
        ),
        reviewed_missing_binding(
            "CreateDomain",
            &["DomainName"],
            "Creates a new search domain. For more information, see Creating a Search Domain in the Amazon CloudSearch Developer Guide .",
        ),
        reviewed_missing_binding(
            "DefineAnalysisScheme",
            &["DomainName", "AnalysisScheme"],
            "Configures an analysis scheme that can be applied to a text or text-array field to define language-specific text processing options. For more information, see Configuring Analysis Schemes in the Amazon CloudSearch Developer Guide…",
        ),
        reviewed_missing_binding(
            "DefineExpression",
            &["DomainName", "Expression"],
            "Configures an Expression for the search domain. Used to create new expressions and modify existing ones. If the expression exists, the new configuration replaces the old one. For more information, see Configuring Expressions in…",
        ),
        reviewed_missing_binding(
            "DefineIndexField",
            &["DomainName", "IndexField"],
            "Configures an IndexField for the search domain. Used to create new fields and modify existing ones. You must specify the name of the domain you are configuring and an index field configuration. The index field configuration…",
        ),
        reviewed_missing_binding(
            "DefineSuggester",
            &["DomainName", "Suggester"],
            "Configures a suggester for a domain. A suggester enables you to display possible matches before users finish typing their queries. When you configure a suggester, you must specify the name of the text field you want to search for…",
        ),
        reviewed_missing_binding(
            "DeleteAnalysisScheme",
            &["DomainName", "AnalysisSchemeName"],
            "Deletes an analysis scheme. For more information, see Configuring Analysis Schemes in the Amazon CloudSearch Developer Guide .",
        ),
        reviewed_missing_binding(
            "DeleteDomain",
            &["DomainName"],
            "Permanently deletes a search domain and all of its data. Once a domain has been deleted, it cannot be recovered. For more information, see Deleting a Search Domain in the Amazon CloudSearch Developer Guide .",
        ),
        reviewed_missing_binding(
            "DeleteExpression",
            &["DomainName", "ExpressionName"],
            "Removes an Expression from the search domain. For more information, see Configuring Expressions in the Amazon CloudSearch Developer Guide .",
        ),
        reviewed_missing_binding(
            "DeleteIndexField",
            &["DomainName", "IndexFieldName"],
            "Removes an IndexField from the search domain. For more information, see Configuring Index Fields in the Amazon CloudSearch Developer Guide .",
        ),
        reviewed_missing_binding(
            "DeleteSuggester",
            &["DomainName", "SuggesterName"],
            "Deletes a suggester. For more information, see Getting Search Suggestions in the Amazon CloudSearch Developer Guide .",
        ),
        reviewed_missing_binding(
            "DescribeAnalysisSchemes",
            &["DomainName"],
            "Gets the analysis schemes configured for a domain. An analysis scheme defines language-specific text processing options for a text field. Can be limited to specific analysis schemes by name. By default, shows all analysis schemes…",
        ),
        reviewed_missing_binding(
            "DescribeAvailabilityOptions",
            &["DomainName"],
            "Gets the availability options configured for a domain. By default, shows the configuration with any pending changes. Set the Deployed option to true to show the active configuration and exclude pending changes. For more…",
        ),
        reviewed_missing_binding(
            "DescribeDomainEndpointOptions",
            &["DomainName"],
            "Returns the domain's endpoint options, specifically whether all requests to the domain must arrive over HTTPS. For more information, see Configuring Domain Endpoint Options in the Amazon CloudSearch Developer Guide .",
        ),
        (
            "DescribeDomains",
            OperationOverlay {
                queryable: vec![path("ARN")?],
                ..super::regional_arn("DomainStatusList", "ARN", None)?
            },
        ),
        reviewed_missing_binding(
            "DescribeExpressions",
            &["DomainName"],
            "Gets the expressions configured for the search domain. Can be limited to specific expressions by name. By default, shows all expressions and includes any pending changes to the configuration. Set the Deployed option to true to…",
        ),
        reviewed_missing_binding(
            "DescribeIndexFields",
            &["DomainName"],
            "Gets information about the index fields configured for the search domain. Can be limited to specific fields by name. By default, shows all fields and includes any pending changes to the configuration. Set the Deployed option to…",
        ),
        reviewed_missing_binding(
            "DescribeScalingParameters",
            &["DomainName"],
            "Gets the scaling parameters configured for a domain. A domain's scaling parameters specify the desired search instance type and replication count. For more information, see Configuring Scaling Options in the Amazon CloudSearch…",
        ),
        reviewed_missing_binding(
            "DescribeServiceAccessPolicies",
            &["DomainName"],
            "Gets information about the access policies that control access to the domain's document and search endpoints. By default, shows the configuration with any pending changes. Set the Deployed option to true to show the active…",
        ),
        reviewed_missing_binding(
            "DescribeSuggesters",
            &["DomainName"],
            "Gets the suggesters configured for a domain. A suggester enables you to display possible matches before users finish typing their queries. Can be limited to specific suggesters by name. By default, shows all suggesters and…",
        ),
        reviewed_missing_binding(
            "IndexDocuments",
            &["DomainName"],
            "Tells the search domain to start indexing its documents using the latest indexing options. This operation must be invoked to activate options whose OptionStatus is RequiresIndexDocuments .",
        ),
        (
            "ListDomainNames",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is DomainNames; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all search domains owned by an account.",
            ),
        ),
        reviewed_missing_binding(
            "UpdateAvailabilityOptions",
            &["DomainName", "MultiAZ"],
            "Configures the availability options for a domain. Enabling the Multi-AZ option expands an Amazon CloudSearch domain to an additional Availability Zone in the same Region to increase fault tolerance in the event of a service…",
        ),
        reviewed_missing_binding(
            "UpdateDomainEndpointOptions",
            &["DomainName", "DomainEndpointOptions"],
            "Updates the domain's endpoint options, specifically whether all requests to the domain must arrive over HTTPS. For more information, see Configuring Domain Endpoint Options in the Amazon CloudSearch Developer Guide .",
        ),
        reviewed_missing_binding(
            "UpdateScalingParameters",
            &["DomainName", "ScalingParameters"],
            "Configures scaling parameters for a domain. A domain's scaling parameters specify the desired search instance type and replication count. Amazon CloudSearch will still automatically scale your domain based on the volume of data…",
        ),
        reviewed_missing_binding(
            "UpdateServiceAccessPolicies",
            &["DomainName", "AccessPolicies"],
            "Configures the access rules that control access to the domain's document and search endpoints. For more information, see Configuring Access for an Amazon CloudSearch Domain .",
        ),
    ])
}
