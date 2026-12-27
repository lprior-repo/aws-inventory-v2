use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        key_listing("DescribeAgents", "agentsInfo", "agentId", "nextToken")?,
        key_listing(
            "DescribeContinuousExports",
            "descriptions",
            "exportId",
            "nextToken",
        )?,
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
    ])
}

reviewed_deferrals! {
    "AssociateConfigurationItemsToApplication" => Requires(&["applicationConfigurationId", "configurationIds"], "Associates one or more configuration items with an application."),
    "BatchDeleteAgents" => Requires(&["deleteAgents"], "Deletes one or more agents or collectors as specified by ID. Deleting an agent or collector does not delete the previously discovered data. To delete the data collected, use StartBatchDeleteConfigurationTask ."),
    "BatchDeleteImportData" => Requires(&["importTaskIds"], "Deletes one or more import tasks, each identified by their import ID. Each import task has a number of records that can identify servers or applications. Amazon Web Services Application Discovery Service has built-in matching…"),
    "CreateApplication" => Requires(&["name"], "Creates an application with the given name and description."),
    "CreateTags" => Requires(&["configurationIds", "tags"], "Creates one or more tags for configuration items. Tags are metadata that help you categorize IT assets. This API accepts a list of multiple configuration items. Do not store sensitive information (like personal data) in tags."),
    "DeleteApplications" => Requires(&["configurationIds"], "Deletes a list of applications and their associations with configuration items."),
    "DeleteTags" => Requires(&["configurationIds"], "Deletes the association between configuration items and one or more tags. This API accepts a list of multiple configuration items."),
    "DescribeBatchDeleteConfigurationTask" => Requires(&["taskId"], "Takes a unique deletion task identifier as input and returns metadata about a configuration deletion task."),
    "DescribeConfigurations" => Requires(&["configurationIds"], "Retrieves attributes for a list of configuration item IDs. All of the supplied IDs must be for the same asset type from one of the following: server application process connection Output fields are specific to the asset type…"),
    "DescribeTags" => Output("tags", "Retrieves a list of configuration items that have tags as specified by the key-value pairs, name and value, passed to the optional parameter filters . There are three valid tag filter names: tagKey tagValue configurationId Also,…"),
    "DisassociateConfigurationItemsFromApplication" => Requires(&["applicationConfigurationId", "configurationIds"], "Disassociates one or more configuration items from an application."),
    "ExportConfigurations" => Output("exportId", "Deprecated. Use StartExportTask instead. Exports all discovered configuration data to an Amazon S3 bucket or an application that enables you to view and evaluate the data. Data includes tags and tag associations, processes,…"),
    "GetDiscoverySummary" => Output("servers, applications, serversMappedToApplications, serversMappedtoTags, agentSummary, connectorSummary, meCollectorSummary, agentlessCollectorSummary", "Retrieves a short summary of discovered assets. This API operation takes no request parameters and is called as is at the command prompt as shown in the example."),
    "ListConfigurations" => Requires(&["configurationType"], "Retrieves a list of configuration items as specified by the value passed to the required parameter configurationType . Optional filtering may be applied to refine search results."),
    "ListServerNeighbors" => Requires(&["configurationId"], "Retrieves a list of servers that are one network hop away from a specified server."),
    "StartBatchDeleteConfigurationTask" => Requires(&["configurationType", "configurationIds"], "Takes a list of configurationId as input and starts an asynchronous deletion task to remove the configurationItems. Returns a unique deletion task identifier."),
    "StartContinuousExport" => Output("exportId, s3Bucket, startTime, dataSource, schemaStorageConfig", "Start the continuous flow of agent's discovered data into Amazon Athena."),
    "StartDataCollectionByAgentIds" => Requires(&["agentIds"], "Instructs the specified agents to start collecting data."),
    "StartExportTask" => Output("exportId", "Begins the export of a discovered data report to an Amazon S3 bucket managed by Amazon Web Services. Exports might provide an estimate of fees and savings based on certain information that you provide. Fee estimates do not…"),
    "StartImportTask" => Requires(&["name", "importUrl"], "Starts an import task, which allows you to import details of your on-premises environment directly into Amazon Web Services Migration Hub without having to use the Amazon Web Services Application Discovery Service (Application…"),
    "StopContinuousExport" => Requires(&["exportId"], "Stop the continuous flow of agent's discovered data into Amazon Athena."),
    "StopDataCollectionByAgentIds" => Requires(&["agentIds"], "Instructs the specified agents to stop collecting data."),
    "UpdateApplication" => Requires(&["configurationId"], "Updates metadata about an application."),
}
