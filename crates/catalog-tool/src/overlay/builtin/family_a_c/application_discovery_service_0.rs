use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateConfigurationItemsToApplication",
            deferred_missing_binding(
                &["applicationConfigurationId", "configurationIds"],
                "Associates one or more configuration items with an application.",
            ),
        ),
        (
            "BatchDeleteAgents",
            deferred_missing_binding(
                &["deleteAgents"],
                "Deletes one or more agents or collectors as specified by ID. Deleting an agent or collector does not delete the previously discovered data. To delete the data collected, use StartBatchDeleteConfigurationTask .",
            ),
        ),
        (
            "BatchDeleteImportData",
            deferred_missing_binding(
                &["importTaskIds"],
                "Deletes one or more import tasks, each identified by their import ID. Each import task has a number of records that can identify servers or applications. Amazon Web Services Application Discovery Service has built-in matching…",
            ),
        ),
        (
            "CreateApplication",
            deferred_missing_binding(
                &["name"],
                "Creates an application with the given name and description.",
            ),
        ),
        (
            "CreateTags",
            deferred_missing_binding(
                &["configurationIds", "tags"],
                "Creates one or more tags for configuration items. Tags are metadata that help you categorize IT assets. This API accepts a list of multiple configuration items. Do not store sensitive information (like personal data) in tags.",
            ),
        ),
        (
            "DeleteApplications",
            deferred_missing_binding(
                &["configurationIds"],
                "Deletes a list of applications and their associations with configuration items.",
            ),
        ),
        (
            "DeleteTags",
            deferred_missing_binding(
                &["configurationIds"],
                "Deletes the association between configuration items and one or more tags. This API accepts a list of multiple configuration items.",
            ),
        ),
        (
            "DescribeAgents",
            OperationOverlay {
                queryable: vec![path("agentId")?],
                ..read(
                    "agentsInfo",
                    Identity::Key(vec![path("agentId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeBatchDeleteConfigurationTask",
            deferred_missing_binding(
                &["taskId"],
                "Takes a unique deletion task identifier as input and returns metadata about a configuration deletion task.",
            ),
        ),
        (
            "DescribeConfigurations",
            deferred_missing_binding(
                &["configurationIds"],
                "Retrieves attributes for a list of configuration item IDs. All of the supplied IDs must be for the same asset type from one of the following: server application process connection Output fields are specific to the asset type…",
            ),
        ),
        (
            "DescribeContinuousExports",
            OperationOverlay {
                queryable: vec![path("exportId")?],
                ..read(
                    "descriptions",
                    Identity::Key(vec![path("exportId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeExportConfigurations",
            OperationOverlay {
                exclude_response_members: vec![path("exportsInfo.configurationsDownloadUrl")?],
                ..read(
                    "exportsInfo",
                    Identity::Key(vec![path("exportId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeExportTasks",
            OperationOverlay {
                exclude_response_members: vec![path("exportsInfo.configurationsDownloadUrl")?],
                ..read(
                    "exportsInfo",
                    Identity::Key(vec![path("exportId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeImportTasks",
            OperationOverlay {
                exclude_response_members: vec![
                    path("tasks.importUrl")?,
                    path("tasks.errorsAndFailedEntriesZip")?,
                ],
                ..read(
                    "tasks",
                    Identity::Key(vec![path("importTaskId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeTags",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is tags; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves a list of configuration items that have tags as specified by the key-value pairs, name and value, passed to the optional parameter filters . There are three valid tag filter names: tagKey tagValue configurationId Also,…",
            ),
        ),
        (
            "DisassociateConfigurationItemsFromApplication",
            deferred_missing_binding(
                &["applicationConfigurationId", "configurationIds"],
                "Disassociates one or more configuration items from an application.",
            ),
        ),
        (
            "ExportConfigurations",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is exportId; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Deprecated. Use StartExportTask instead. Exports all discovered configuration data to an Amazon S3 bucket or an application that enables you to view and evaluate the data. Data includes tags and tag associations, processes,…",
            ),
        ),
        (
            "GetDiscoverySummary",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is servers, applications, serversMappedToApplications, serversMappedtoTags, agentSummary, connectorSummary, meCollectorSummary, agentlessCollectorSummary; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves a short summary of discovered assets. This API operation takes no request parameters and is called as is at the command prompt as shown in the example.",
            ),
        ),
        (
            "ListConfigurations",
            deferred_missing_binding(
                &["configurationType"],
                "Retrieves a list of configuration items as specified by the value passed to the required parameter configurationType . Optional filtering may be applied to refine search results.",
            ),
        ),
        (
            "ListServerNeighbors",
            deferred_missing_binding(
                &["configurationId"],
                "Retrieves a list of servers that are one network hop away from a specified server.",
            ),
        ),
        (
            "StartBatchDeleteConfigurationTask",
            deferred_missing_binding(
                &["configurationType", "configurationIds"],
                "Takes a list of configurationId as input and starts an asynchronous deletion task to remove the configurationItems. Returns a unique deletion task identifier.",
            ),
        ),
        (
            "StartContinuousExport",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is exportId, s3Bucket, startTime, dataSource, schemaStorageConfig; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Start the continuous flow of agent's discovered data into Amazon Athena.",
            ),
        ),
        (
            "StartDataCollectionByAgentIds",
            deferred_missing_binding(
                &["agentIds"],
                "Instructs the specified agents to start collecting data.",
            ),
        ),
        (
            "StartExportTask",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is exportId; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Begins the export of a discovered data report to an Amazon S3 bucket managed by Amazon Web Services. Exports might provide an estimate of fees and savings based on certain information that you provide. Fee estimates do not…",
            ),
        ),
        (
            "StartImportTask",
            deferred_missing_binding(
                &["name", "importUrl"],
                "Starts an import task, which allows you to import details of your on-premises environment directly into Amazon Web Services Migration Hub without having to use the Amazon Web Services Application Discovery Service (Application…",
            ),
        ),
        (
            "StopContinuousExport",
            deferred_missing_binding(
                &["exportId"],
                "Stop the continuous flow of agent's discovered data into Amazon Athena.",
            ),
        ),
        (
            "StopDataCollectionByAgentIds",
            deferred_missing_binding(
                &["agentIds"],
                "Instructs the specified agents to stop collecting data.",
            ),
        ),
        (
            "UpdateApplication",
            deferred_missing_binding(
                &["configurationId"],
                "Updates metadata about an application.",
            ),
        ),
    ])
}
