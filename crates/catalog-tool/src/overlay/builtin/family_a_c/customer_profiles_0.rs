use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AddProfileKey",
            deferred_missing_binding(
                &["ProfileId", "KeyName", "Values", "DomainName"],
                "Associates a new key value with a specific profile, such as a Contact Record ContactId. A profile object can have a single unique key and any number of additional keys that can be used to identify the profile that it belongs to.",
            ),
        ),
        (
            "AssociateStreamForSegments",
            deferred_missing_binding(
                &["DomainName", "DestinationArn", "DestinationRoleArn"],
                "Associates an Amazon Kinesis data stream to receive segment membership events for a given domain. This is a domain-level configuration that applies to all segment subscriptions within the domain. A domain can have only one…",
            ),
        ),
        (
            "BatchGetCalculatedAttributeForProfile",
            deferred_missing_binding(
                &["CalculatedAttributeName", "DomainName", "ProfileIds"],
                "Fetch the possible attribute values given the attribute name.",
            ),
        ),
        (
            "BatchGetProfile",
            deferred_missing_binding(&["DomainName", "ProfileIds"], "Get a batch of profiles."),
        ),
        (
            "BatchPutProfileObject",
            deferred_missing_binding(
                &["DomainName", "ObjectTypeName", "Items"],
                "Adds multiple profile objects to a domain of a given ObjectType in a single API call. When adding a specific profile object, like a Contact Record, an inferred profile can get created if it is not mapped to an existing profile.…",
            ),
        ),
        (
            "CreateCalculatedAttributeDefinition",
            deferred_missing_binding(
                &[
                    "DomainName",
                    "CalculatedAttributeName",
                    "AttributeDetails",
                    "Statistic",
                ],
                "Creates a new calculated attribute definition. After creation, new object data ingested into Customer Profiles will be included in the calculated attribute, which can be retrieved for a profile using the…",
            ),
        ),
        (
            "CreateDomain",
            deferred_missing_binding(
                &["DomainName", "DefaultExpirationDays"],
                "Creates a domain, which is a container for all customer data, such as customer profile attributes, object types, profile keys, and encryption keys. You can create multiple domains, and each domain can have multiple third-party…",
            ),
        ),
        (
            "CreateDomainLayout",
            deferred_missing_binding(
                &[
                    "DomainName",
                    "LayoutDefinitionName",
                    "Description",
                    "DisplayName",
                    "LayoutType",
                    "Layout",
                ],
                "Creates the layout to view data for a specific domain. This API can only be invoked from the Amazon Connect admin website.",
            ),
        ),
        (
            "CreateEventStream",
            deferred_missing_binding(
                &["DomainName", "Uri", "EventStreamName"],
                "Creates an event stream, which is a subscription to real-time events, such as when profiles are created and updated through Connect Customer Customer Profiles. Each event stream can be associated with only one Kinesis Data Stream…",
            ),
        ),
        (
            "CreateEventTrigger",
            deferred_missing_binding(
                &[
                    "DomainName",
                    "EventTriggerName",
                    "ObjectTypeName",
                    "EventTriggerConditions",
                ],
                "Creates an event trigger, which specifies the rules when to perform action based on customer's ingested data. Each event stream can be associated with only one integration in the same region and AWS account as the event stream.",
            ),
        ),
        (
            "CreateIntegrationWorkflow",
            deferred_missing_binding(
                &[
                    "DomainName",
                    "WorkflowType",
                    "IntegrationConfig",
                    "ObjectTypeName",
                    "RoleArn",
                ],
                "Creates an integration workflow. An integration workflow is an async process which ingests historic data and sets up an integration for ongoing updates. The supported Amazon AppFlow sources are Salesforce, ServiceNow, and Marketo.",
            ),
        ),
        (
            "CreateProfile",
            deferred_missing_binding(
                &["DomainName"],
                "Creates a standard profile. A standard profile represents the following attributes for a customer profile in a domain.",
            ),
        ),
        (
            "CreateRecommender",
            deferred_missing_binding(
                &["DomainName", "RecommenderName", "RecommenderRecipeName"],
                "Creates a recommender",
            ),
        ),
        (
            "CreateRecommenderFilter",
            deferred_missing_binding(
                &[
                    "DomainName",
                    "RecommenderFilterName",
                    "RecommenderFilterExpression",
                ],
                "Creates a recommender filter. A recommender filter specifies which items to include or exclude from recommendations.",
            ),
        ),
        (
            "CreateRecommenderSchema",
            deferred_missing_binding(
                &["DomainName", "RecommenderSchemaName", "Fields"],
                "Creates a recommender schema. A recommender schema defines the set of data columns available for training recommenders and filters under a domain.",
            ),
        ),
        (
            "CreateSegmentDefinition",
            deferred_missing_binding(
                &["DomainName", "SegmentDefinitionName", "DisplayName"],
                "Creates a segment definition associated to the given domain.",
            ),
        ),
        (
            "CreateSegmentEstimate",
            deferred_missing_binding(&["DomainName"], "Creates a segment estimate query."),
        ),
        (
            "CreateSegmentSnapshot",
            deferred_missing_binding(
                &["DomainName", "SegmentDefinitionName", "DataFormat"],
                "Triggers a job to export a segment to a specified destination.",
            ),
        ),
        (
            "CreateUploadJob",
            deferred_missing_binding(
                &["DomainName", "DisplayName", "Fields", "UniqueKey"],
                "Creates an Upload job to ingest data for segment imports. The metadata is created for the job with the provided field mapping and unique key.",
            ),
        ),
        (
            "DeleteCalculatedAttributeDefinition",
            deferred_missing_binding(
                &["DomainName", "CalculatedAttributeName"],
                "Deletes an existing calculated attribute definition. Note that deleting a default calculated attribute is possible, however once deleted, you will be unable to undo that action and will need to recreate it on your own using the…",
            ),
        ),
        (
            "DeleteDomain",
            deferred_missing_binding(
                &["DomainName"],
                "Deletes a specific domain and all of its customer data, such as customer profile attributes and their related objects.",
            ),
        ),
        (
            "DeleteDomainLayout",
            deferred_missing_binding(
                &["DomainName", "LayoutDefinitionName"],
                "Deletes the layout used to view data for a specific domain. This API can only be invoked from the Amazon Connect admin website.",
            ),
        ),
        (
            "DeleteDomainObjectType",
            deferred_missing_binding(
                &["DomainName", "ObjectTypeName"],
                "Delete a DomainObjectType for the given Domain and ObjectType name.",
            ),
        ),
        (
            "DeleteEventStream",
            deferred_missing_binding(
                &["DomainName", "EventStreamName"],
                "Disables and deletes the specified event stream.",
            ),
        ),
        (
            "DeleteEventTrigger",
            deferred_missing_binding(
                &["DomainName", "EventTriggerName"],
                "Disable and deletes the Event Trigger. You cannot delete an Event Trigger with an active Integration associated.",
            ),
        ),
        (
            "DeleteIntegration",
            deferred_missing_binding(
                &["DomainName", "Uri"],
                "Removes an integration from a specific domain.",
            ),
        ),
        (
            "DeleteProfile",
            deferred_missing_binding(
                &["ProfileId", "DomainName"],
                "Deletes the standard customer profile and all data pertaining to the profile.",
            ),
        ),
        (
            "DeleteProfileKey",
            deferred_missing_binding(
                &["ProfileId", "KeyName", "Values", "DomainName"],
                "Removes a searchable key from a customer profile.",
            ),
        ),
        (
            "DeleteProfileObject",
            deferred_missing_binding(
                &[
                    "ProfileId",
                    "ProfileObjectUniqueKey",
                    "ObjectTypeName",
                    "DomainName",
                ],
                "Removes an object associated with a profile of a given ProfileObjectType.",
            ),
        ),
        (
            "DeleteProfileObjectType",
            deferred_missing_binding(
                &["DomainName", "ObjectTypeName"],
                "Removes a ProfileObjectType from a specific domain as well as removes all the ProfileObjects of that type. It also disables integrations from this specific ProfileObjectType. In addition, it scrubs all of the fields of the…",
            ),
        ),
        (
            "DeleteRecommender",
            deferred_missing_binding(&["DomainName", "RecommenderName"], "Deletes a recommender."),
        ),
        (
            "DeleteRecommenderFilter",
            deferred_missing_binding(
                &["DomainName", "RecommenderFilterName"],
                "Deletes a recommender filter from a domain.",
            ),
        ),
        (
            "DeleteRecommenderSchema",
            deferred_missing_binding(
                &["DomainName", "RecommenderSchemaName"],
                "Deletes a recommender schema from a domain.",
            ),
        ),
        (
            "DeleteSegmentDefinition",
            deferred_missing_binding(
                &["DomainName", "SegmentDefinitionName"],
                "Deletes a segment definition from the domain.",
            ),
        ),
        (
            "DeleteSegmentSubscription",
            deferred_missing_binding(
                &["DomainName", "SegmentDefinitionName"],
                "Deletes a segment subscription for membership events. All active event notifications for this segment are stopped.",
            ),
        ),
        (
            "DeleteWorkflow",
            deferred_missing_binding(
                &["DomainName", "WorkflowId"],
                "Deletes the specified workflow and all its corresponding resources. This is an async process.",
            ),
        ),
        (
            "DetectProfileObjectType",
            deferred_missing_binding(
                &["Objects", "DomainName"],
                "The process of detecting profile object type mapping by using given objects.",
            ),
        ),
        (
            "DisassociateStreamForSegments",
            deferred_missing_binding(
                &["DomainName"],
                "Disassociates the Amazon Kinesis data stream configured for segment membership events. All active segment subscriptions delivering events to this stream are eventually stopped.",
            ),
        ),
        (
            "GetAutoMergingPreview",
            deferred_missing_binding(
                &["DomainName", "Consolidation", "ConflictResolution"],
                "Tests the auto-merging settings of your Identity Resolution Job without merging your data. It randomly selects a sample of matching groups from the existing matching results, and applies the automerging settings that you…",
            ),
        ),
        (
            "GetCalculatedAttributeDefinition",
            deferred_missing_binding(
                &["DomainName", "CalculatedAttributeName"],
                "Provides more information on a calculated attribute definition for Customer Profiles.",
            ),
        ),
        (
            "GetCalculatedAttributeForProfile",
            deferred_missing_binding(
                &["DomainName", "ProfileId", "CalculatedAttributeName"],
                "Retrieve a calculated attribute for a customer profile.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetDomain",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("DomainName")?,
                    Binding::From {
                        operation: name("ListDomains")?,
                        path: path("DomainName")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("Tags")?),
                queryable: vec![path("DomainName")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("DomainName")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetDomainLayout",
            deferred_missing_binding(
                &["DomainName", "LayoutDefinitionName"],
                "Gets the layout to view data for a specific domain. This API can only be invoked from the Amazon Connect admin website.",
            ),
        ),
        (
            "GetDomainObjectType",
            deferred_missing_binding(
                &["DomainName", "ObjectTypeName"],
                "Return a DomainObjectType for the input Domain and ObjectType names.",
            ),
        ),
        (
            "GetEventStream",
            deferred_missing_binding(
                &["DomainName", "EventStreamName"],
                "Returns information about the specified event stream in a specific domain.",
            ),
        ),
        (
            "GetEventTrigger",
            deferred_missing_binding(
                &["DomainName", "EventTriggerName"],
                "Get a specific Event Trigger from the domain.",
            ),
        ),
        (
            "GetIdentityResolutionJob",
            deferred_missing_binding(
                &["DomainName", "JobId"],
                "Returns information about an Identity Resolution Job in a specific domain. Identity Resolution Jobs are set up using the Amazon Connect admin console. For more information, see Use Identity Resolution to consolidate similar…",
            ),
        ),
        (
            "GetIntegration",
            deferred_missing_binding(
                &["DomainName", "Uri"],
                "Returns an integration for a domain.",
            ),
        ),
        (
            "GetMatches",
            deferred_missing_binding(
                &["DomainName"],
                "Before calling this API, use CreateDomain or UpdateDomain to enable identity resolution: set Matching to true. GetMatches returns potentially matching profiles, based on the results of the latest run of a machine learning…",
            ),
        ),
        (
            "GetObjectTypeAttributeStatistics",
            deferred_missing_binding(
                &["DomainName", "ObjectTypeName", "AttributeName"],
                "The GetObjectTypeAttributeValues API delivers statistical insights about attributes within a specific object type, but is exclusively available for domains with data store enabled. This API performs daily calculations to provide…",
            ),
        ),
        (
            "GetProfileHistoryRecord",
            deferred_missing_binding(
                &["DomainName", "ProfileId", "Id"],
                "Returns a history record for a specific profile, for a specific domain.",
            ),
        ),
        (
            "GetProfileObjectType",
            deferred_missing_binding(
                &["DomainName", "ObjectTypeName"],
                "Returns the object types for a specific domain.",
            ),
        ),
        (
            "GetProfileObjectTypeTemplate",
            deferred_missing_binding(
                &["TemplateId"],
                "Returns the template information for a specific object type. A template is a predefined ProfileObjectType, such as “Salesforce-Account” or “Salesforce-Contact.” When a user sends a ProfileObject, using the PutProfileObject API,…",
            ),
        ),
        (
            "GetProfileRecommendations",
            deferred_missing_binding(
                &["DomainName", "ProfileId", "RecommenderName"],
                "Fetches the recommendations for a profile in the input Customer Profiles domain. Fetches all the profile recommendations",
            ),
        ),
        (
            "GetRecommender",
            deferred_missing_binding(
                &["DomainName", "RecommenderName"],
                "Retrieves a recommender.",
            ),
        ),
        (
            "GetRecommenderFilter",
            deferred_missing_binding(
                &["DomainName", "RecommenderFilterName"],
                "Retrieves information about a specific recommender filter in a domain.",
            ),
        ),
        (
            "GetRecommenderSchema",
            deferred_missing_binding(
                &["DomainName", "RecommenderSchemaName"],
                "Retrieves information about a specific recommender schema in a domain.",
            ),
        ),
        (
            "GetSegmentDefinition",
            deferred_missing_binding(
                &["DomainName", "SegmentDefinitionName"],
                "Gets a segment definition from the domain.",
            ),
        ),
        (
            "GetSegmentEstimate",
            deferred_missing_binding(
                &["DomainName", "EstimateId"],
                "Gets the result of a segment estimate query.",
            ),
        ),
        (
            "GetSegmentMembership",
            deferred_missing_binding(
                &["DomainName", "SegmentDefinitionName", "ProfileIds"],
                "Determines if the given profiles are within a segment.",
            ),
        ),
        (
            "GetSegmentSnapshot",
            deferred_missing_binding(
                &["DomainName", "SegmentDefinitionName", "SnapshotId"],
                "Retrieve the latest status of a segment snapshot.",
            ),
        ),
        (
            "GetSegmentSubscription",
            deferred_missing_binding(
                &["DomainName", "SegmentDefinitionName"],
                "Returns the current subscription configuration, execution schedule, and status for segment membership events.",
            ),
        ),
        (
            "GetSimilarProfiles",
            deferred_missing_binding(
                &["DomainName", "MatchType", "SearchKey", "SearchValue"],
                "Returns a set of profiles that belong to the same matching group using the matchId or profileId . You can also specify the type of matching that you want for finding similar profiles using either RULE_BASED_MATCHING or…",
            ),
        ),
        (
            "GetStreamForSegments",
            deferred_missing_binding(
                &["DomainName"],
                "Returns information about the segment membership event stream configured for a specific domain, including the stream state and associated segments.",
            ),
        ),
        (
            "GetUploadJob",
            deferred_missing_binding(
                &["DomainName", "JobId"],
                "This API retrieves the details of a specific upload job.",
            ),
        ),
        (
            "GetUploadJobPath",
            deferred_missing_binding(
                &["DomainName", "JobId"],
                "This API retrieves the pre-signed URL and client token for uploading the file associated with the upload job.",
            ),
        ),
        (
            "GetWorkflow",
            deferred_missing_binding(
                &["DomainName", "WorkflowId"],
                "Get details of specified workflow.",
            ),
        ),
        (
            "GetWorkflowSteps",
            deferred_missing_binding(
                &["DomainName", "WorkflowId"],
                "Get granular list of steps in workflow.",
            ),
        ),
        (
            "ListAccountIntegrations",
            deferred_missing_binding(
                &["Uri"],
                "Lists all of the integrations associated to a specific URI in the AWS account.",
            ),
        ),
        (
            "ListCalculatedAttributeDefinitions",
            deferred_missing_binding(
                &["DomainName"],
                "Lists calculated attribute definitions for Customer Profiles",
            ),
        ),
        (
            "ListCalculatedAttributesForProfile",
            deferred_missing_binding(
                &["DomainName", "ProfileId"],
                "Retrieve a list of calculated attributes for a customer profile.",
            ),
        ),
        (
            "ListDomainLayouts",
            deferred_missing_binding(
                &["DomainName"],
                "Lists the existing layouts that can be used to view data for a specific domain. This API can only be invoked from the Amazon Connect admin website.",
            ),
        ),
        (
            "ListDomainObjectTypes",
            deferred_missing_binding(
                &["DomainName"],
                "List all DomainObjectType(s) in a Customer Profiles domain.",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListDomains",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("DomainName")?],
                ..read(
                    "Items",
                    Identity::Key(vec![path("DomainName")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListEventStreams",
            deferred_missing_binding(
                &["DomainName"],
                "Returns a list of all the event streams in a specific domain.",
            ),
        ),
        (
            "ListEventTriggers",
            deferred_missing_binding(&["DomainName"], "List all Event Triggers under a domain."),
        ),
        (
            "ListIdentityResolutionJobs",
            deferred_missing_binding(
                &["DomainName"],
                "Lists all of the Identity Resolution Jobs in your domain. The response sorts the list by JobStartTime .",
            ),
        ),
        (
            "ListIntegrations",
            deferred_missing_binding(
                &["DomainName"],
                "Lists all of the integrations in your domain.",
            ),
        ),
        (
            "ListObjectTypeAttributeValues",
            deferred_missing_binding(
                &["DomainName", "ObjectTypeName", "AttributeName"],
                "The ListObjectTypeAttributeValues API provides access to the most recent distinct values for any specified attribute, making it valuable for real-time data validation and consistency checks within your object types. This API…",
            ),
        ),
        (
            "ListObjectTypeAttributes",
            deferred_missing_binding(
                &["DomainName", "ObjectTypeName"],
                "Fetch the possible attribute values given the attribute name.",
            ),
        ),
        (
            "ListProfileAttributeValues",
            deferred_missing_binding(
                &["DomainName", "AttributeName"],
                "Fetch the possible attribute values given the attribute name.",
            ),
        ),
        (
            "ListProfileHistoryRecords",
            deferred_missing_binding(
                &["DomainName", "ProfileId"],
                "Returns a list of history records for a specific profile, for a specific domain.",
            ),
        ),
        (
            "ListProfileObjectTypeTemplates",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Items; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all of the template information for object types.",
            ),
        ),
        (
            "ListProfileObjectTypes",
            deferred_missing_binding(
                &["DomainName"],
                "Lists all of the templates available within the service.",
            ),
        ),
        (
            "ListProfileObjects",
            deferred_missing_binding(
                &["DomainName", "ObjectTypeName", "ProfileId"],
                "Returns a list of objects associated with a profile of a given ProfileObjectType.",
            ),
        ),
        (
            "ListRecommenderFilters",
            deferred_missing_binding(
                &["DomainName"],
                "Returns a list of recommender filters in the specified domain.",
            ),
        ),
        (
            "ListRecommenderRecipes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is RecommenderRecipes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns a list of available recommender recipes that can be used to create recommenders.",
            ),
        ),
        (
            "ListRecommenderSchemas",
            deferred_missing_binding(
                &["DomainName"],
                "Returns a list of recommender schemas in the specified domain.",
            ),
        ),
        (
            "ListRecommenders",
            deferred_missing_binding(
                &["DomainName"],
                "Returns a list of recommenders in the specified domain.",
            ),
        ),
        (
            "ListRuleBasedMatches",
            deferred_missing_binding(
                &["DomainName"],
                "Returns a set of MatchIds that belong to the given domain.",
            ),
        ),
        (
            "ListSegmentDefinitions",
            deferred_missing_binding(
                &["DomainName"],
                "Lists all segment definitions under a domain.",
            ),
        ),
        (
            "ListSegmentSubscriptionEvents",
            deferred_missing_binding(
                &["DomainName", "SegmentDefinitionName"],
                "Returns the most recent membership events for a segment. Each event represents a profile that entered or exited the segment. This operation is paginated.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Displays the tags associated with an Amazon Connect Customer Profiles resource. In Connect Customer Profiles, domains, profile object types, and integrations can be tagged.",
            ),
        ),
        (
            "ListUploadJobs",
            deferred_missing_binding(
                &["DomainName"],
                "This API retrieves a list of upload jobs for the specified domain.",
            ),
        ),
        (
            "ListWorkflows",
            deferred_missing_binding(&["DomainName"], "Query to list all workflows."),
        ),
        (
            "MergeProfiles",
            deferred_missing_binding(
                &["DomainName", "MainProfileId", "ProfileIdsToBeMerged"],
                "Runs an AWS Lambda job that does the following: All the profileKeys in the ProfileToBeMerged will be moved to the main profile. All the objects in the ProfileToBeMerged will be moved to the main profile. All the ProfileToBeMerged…",
            ),
        ),
        (
            "PutDomainObjectType",
            deferred_missing_binding(
                &["DomainName", "ObjectTypeName", "Fields"],
                "Create/Update a DomainObjectType in a Customer Profiles domain. To create a new DomainObjectType, Data Store needs to be enabled on the Domain.",
            ),
        ),
        (
            "PutIntegration",
            deferred_missing_binding(
                &["DomainName"],
                "Adds an integration between the service and a third-party service, which includes Amazon AppFlow and Amazon Connect. An integration can belong to only one domain. To add or remove tags on an existing Integration, see TagResource…",
            ),
        ),
        (
            "PutProfileObject",
            deferred_missing_binding(
                &["ObjectTypeName", "Object", "DomainName"],
                "Adds additional objects to customer profiles of a given ObjectType. When adding a specific profile object, like a Contact Record, an inferred profile can get created if it is not mapped to an existing profile. The resulting…",
            ),
        ),
        (
            "PutProfileObjectType",
            deferred_missing_binding(
                &["DomainName", "ObjectTypeName", "Description"],
                "Defines a ProfileObjectType. To add or remove tags on an existing ObjectType, see TagResource / UntagResource .",
            ),
        ),
        (
            "PutSegmentSubscription",
            deferred_missing_binding(
                &["DomainName", "SegmentDefinitionName"],
                "Creates or updates a segment subscription for membership events. When a subscription is created, an initial snapshot is taken and the system begins monitoring for membership changes. You can optionally set a schedule…",
            ),
        ),
        (
            "SearchProfiles",
            deferred_missing_binding(
                &["DomainName", "KeyName", "Values"],
                "Searches for profiles within a specific domain using one or more predefined search keys (e.g., _fullName, _phone, _email, _account, etc.) and/or custom-defined search keys. A search key is a data type pair that consists of a…",
            ),
        ),
        (
            "SearchRecommendations",
            deferred_missing_binding(
                &["DomainName", "KeyName", "KeyValues", "Recommender"],
                "Retrieves recommendations for a profile in a specific domain. The profile is identified using a search key, which consists of a KeyName and a KeyValues list. The KeyName can be a predefined key (for example, _profileId , _phone ,…",
            ),
        ),
        (
            "StartRecommender",
            deferred_missing_binding(
                &["DomainName", "RecommenderName"],
                "Starts a recommender that was previously stopped. Starting a recommender resumes its ability to generate recommendations.",
            ),
        ),
        (
            "StartUploadJob",
            deferred_missing_binding(
                &["DomainName", "JobId"],
                "This API starts the processing of an upload job to ingest profile data.",
            ),
        ),
        (
            "StopRecommender",
            deferred_missing_binding(
                &["DomainName", "RecommenderName"],
                "Stops a recommender, suspending its ability to generate recommendations. The recommender can be restarted later using StartRecommender.",
            ),
        ),
        (
            "StopUploadJob",
            deferred_missing_binding(
                &["DomainName", "JobId"],
                "This API stops the processing of an upload job.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Assigns one or more tags (key-value pairs) to the specified Amazon Connect Customer Profiles resource. Tags can help you organize and categorize your resources. You can also use them to scope user permissions by granting a user…",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes one or more tags from the specified Amazon Connect Customer Profiles resource. In Connect Customer Profiles, domains, profile object types, and integrations can be tagged.",
            ),
        ),
        (
            "UpdateCalculatedAttributeDefinition",
            deferred_missing_binding(
                &["DomainName", "CalculatedAttributeName"],
                "Updates an existing calculated attribute definition. When updating the Conditions, note that increasing the date range of a calculated attribute will not trigger inclusion of historical data greater than the current date range.",
            ),
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "UpdateDomain",
            deferred_missing_binding(
                &["DomainName"],
                "Updates the properties of a domain, including creating or selecting a dead letter queue or an encryption key. After a domain is created, the name can’t be changed. Use this API or CreateDomain to enable identity resolution : set…",
            ),
        ),
        (
            "UpdateDomainLayout",
            deferred_missing_binding(
                &["DomainName", "LayoutDefinitionName"],
                "Updates the layout used to view data for a specific domain. This API can only be invoked from the Amazon Connect admin website.",
            ),
        ),
        (
            "UpdateEventTrigger",
            deferred_missing_binding(
                &["DomainName", "EventTriggerName"],
                "Update the properties of an Event Trigger.",
            ),
        ),
        (
            "UpdateProfile",
            deferred_missing_binding(
                &["DomainName", "ProfileId"],
                "Updates the properties of a profile. The ProfileId is required for updating a customer profile. When calling the UpdateProfile API, specifying an empty string value means that any existing value will be removed. Not specifying a…",
            ),
        ),
        (
            "UpdateRecommender",
            deferred_missing_binding(
                &["DomainName", "RecommenderName"],
                "Updates the properties of an existing recommender, allowing you to modify its configuration and description.",
            ),
        ),
    ])
}
