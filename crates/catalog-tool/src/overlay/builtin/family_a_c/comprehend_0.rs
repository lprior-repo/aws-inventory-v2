use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "BatchDetectDominantLanguage",
            &["TextList"],
            "Determines the dominant language of the input text for a batch of documents. For a list of languages that Amazon Comprehend can detect, see Amazon Comprehend Supported Languages .",
        ),
        reviewed_missing_binding(
            "BatchDetectEntities",
            &["TextList", "LanguageCode"],
            "Inspects the text of a batch of documents for named entities and returns information about them. For more information about named entities, see Entities in the Comprehend Developer Guide.",
        ),
        reviewed_missing_binding(
            "BatchDetectKeyPhrases",
            &["TextList", "LanguageCode"],
            "Detects the key noun phrases found in a batch of documents.",
        ),
        reviewed_missing_binding(
            "BatchDetectSentiment",
            &["TextList", "LanguageCode"],
            "Inspects a batch of documents and returns an inference of the prevailing sentiment, POSITIVE , NEUTRAL , MIXED , or NEGATIVE , in each one.",
        ),
        reviewed_missing_binding(
            "BatchDetectSyntax",
            &["TextList", "LanguageCode"],
            "Inspects the text of a batch of documents for the syntax and part of speech of the words in the document and returns information about them. For more information, see Syntax in the Comprehend Developer Guide.",
        ),
        reviewed_missing_binding(
            "BatchDetectTargetedSentiment",
            &["TextList", "LanguageCode"],
            "Inspects a batch of documents and returns a sentiment analysis for each entity identified in the documents. For more information about targeted sentiment, see Targeted sentiment in the Amazon Comprehend Developer Guide .",
        ),
        reviewed_missing_binding(
            "ClassifyDocument",
            &["EndpointArn"],
            "Creates a classification request to analyze a single document in real-time. ClassifyDocument supports the following model types: Custom classifier - a custom model that you have created and trained. For input, you can provide…",
        ),
        reviewed_missing_binding(
            "ContainsPiiEntities",
            &["Text", "LanguageCode"],
            "Analyzes input text for the presence of personally identifiable information (PII) and returns the labels of identified PII entity types such as name, address, bank account number, or phone number.",
        ),
        reviewed_missing_binding(
            "CreateDataset",
            &["FlywheelArn", "DatasetName", "InputDataConfig"],
            "Creates a dataset to upload training or test data for a model associated with a flywheel. For more information about datasets, see Flywheel overview in the Amazon Comprehend Developer Guide .",
        ),
        reviewed_missing_binding(
            "CreateDocumentClassifier",
            &[
                "DocumentClassifierName",
                "DataAccessRoleArn",
                "InputDataConfig",
                "LanguageCode",
            ],
            "Creates a new document classifier that you can use to categorize documents. To create a classifier, you provide a set of training documents that are labeled with the categories that you want to use. For more information, see…",
        ),
        reviewed_missing_binding(
            "CreateEndpoint",
            &["EndpointName", "DesiredInferenceUnits"],
            "Creates a model-specific endpoint for synchronous inference for a previously trained custom model For information about endpoints, see Managing endpoints .",
        ),
        reviewed_missing_binding(
            "CreateEntityRecognizer",
            &[
                "RecognizerName",
                "DataAccessRoleArn",
                "InputDataConfig",
                "LanguageCode",
            ],
            "Creates an entity recognizer using submitted files. After your CreateEntityRecognizer request is submitted, you can check job status using the DescribeEntityRecognizer API.",
        ),
        reviewed_missing_binding(
            "CreateFlywheel",
            &["FlywheelName", "DataAccessRoleArn", "DataLakeS3Uri"],
            "A flywheel is an Amazon Web Services resource that orchestrates the ongoing training of a model for custom classification or custom entity recognition. You can create a flywheel to start with an existing trained model, or…",
        ),
        reviewed_missing_binding(
            "DeleteDocumentClassifier",
            &["DocumentClassifierArn"],
            "Deletes a previously created document classifier Only those classifiers that are in terminated states (IN_ERROR, TRAINED) will be deleted. If an active inference job is using the model, a ResourceInUseException will be returned.…",
        ),
        reviewed_missing_binding(
            "DeleteEndpoint",
            &["EndpointArn"],
            "Deletes a model-specific endpoint for a previously-trained custom model. All endpoints must be deleted in order for the model to be deleted. For information about endpoints, see Managing endpoints .",
        ),
        reviewed_missing_binding(
            "DeleteEntityRecognizer",
            &["EntityRecognizerArn"],
            "Deletes an entity recognizer. Only those recognizers that are in terminated states (IN_ERROR, TRAINED) will be deleted. If an active inference job is using the model, a ResourceInUseException will be returned. This is an…",
        ),
        reviewed_missing_binding(
            "DeleteFlywheel",
            &["FlywheelArn"],
            "Deletes a flywheel. When you delete the flywheel, Amazon Comprehend does not delete the data lake or the model associated with the flywheel. For more information about flywheels, see Flywheel overview in the Amazon Comprehend…",
        ),
        reviewed_missing_binding(
            "DeleteResourcePolicy",
            &["ResourceArn"],
            "Deletes a resource-based policy that is attached to a custom model.",
        ),
        reviewed_missing_binding(
            "DescribeDataset",
            &["DatasetArn"],
            "Returns information about the dataset that you specify. For more information about datasets, see Flywheel overview in the Amazon Comprehend Developer Guide .",
        ),
        reviewed_missing_binding(
            "DescribeDocumentClassificationJob",
            &["JobId"],
            "Gets the properties associated with a document classification job. Use this operation to get the status of a classification job.",
        ),
        reviewed_missing_binding(
            "DescribeDocumentClassifier",
            &["DocumentClassifierArn"],
            "Gets the properties associated with a document classifier.",
        ),
        reviewed_missing_binding(
            "DescribeDominantLanguageDetectionJob",
            &["JobId"],
            "Gets the properties associated with a dominant language detection job. Use this operation to get the status of a detection job.",
        ),
        reviewed_missing_binding(
            "DescribeEndpoint",
            &["EndpointArn"],
            "Gets the properties associated with a specific endpoint. Use this operation to get the status of an endpoint. For information about endpoints, see Managing endpoints .",
        ),
        reviewed_missing_binding(
            "DescribeEntitiesDetectionJob",
            &["JobId"],
            "Gets the properties associated with an entities detection job. Use this operation to get the status of a detection job.",
        ),
        reviewed_missing_binding(
            "DescribeEntityRecognizer",
            &["EntityRecognizerArn"],
            "Provides details about an entity recognizer including status, S3 buckets containing training data, recognizer metadata, metrics, and so on.",
        ),
        reviewed_missing_binding(
            "DescribeEventsDetectionJob",
            &["JobId"],
            "Gets the status and details of an events detection job.",
        ),
        reviewed_missing_binding(
            "DescribeFlywheel",
            &["FlywheelArn"],
            "Provides configuration information about the flywheel. For more information about flywheels, see Flywheel overview in the Amazon Comprehend Developer Guide .",
        ),
        reviewed_missing_binding(
            "DescribeFlywheelIteration",
            &["FlywheelArn", "FlywheelIterationId"],
            "Retrieve the configuration properties of a flywheel iteration. For more information about flywheels, see Flywheel overview in the Amazon Comprehend Developer Guide .",
        ),
        reviewed_missing_binding(
            "DescribeKeyPhrasesDetectionJob",
            &["JobId"],
            "Gets the properties associated with a key phrases detection job. Use this operation to get the status of a detection job.",
        ),
        reviewed_missing_binding(
            "DescribePiiEntitiesDetectionJob",
            &["JobId"],
            "Gets the properties associated with a PII entities detection job. For example, you can use this operation to get the job status.",
        ),
        reviewed_missing_binding(
            "DescribeResourcePolicy",
            &["ResourceArn"],
            "Gets the details of a resource-based policy that is attached to a custom model, including the JSON body of the policy.",
        ),
        reviewed_missing_binding(
            "DescribeSentimentDetectionJob",
            &["JobId"],
            "Gets the properties associated with a sentiment detection job. Use this operation to get the status of a detection job.",
        ),
        reviewed_missing_binding(
            "DescribeTargetedSentimentDetectionJob",
            &["JobId"],
            "Gets the properties associated with a targeted sentiment detection job. Use this operation to get the status of the job.",
        ),
        reviewed_missing_binding(
            "DescribeTopicsDetectionJob",
            &["JobId"],
            "Gets the properties associated with a topic detection job. Use this operation to get the status of a detection job.",
        ),
        reviewed_missing_binding(
            "DetectDominantLanguage",
            &["Text"],
            "Determines the dominant language of the input text. For a list of languages that Amazon Comprehend can detect, see Amazon Comprehend Supported Languages .",
        ),
        (
            "DetectEntities",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Entities, DocumentMetadata, DocumentType, Blocks, Errors; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Detects named entities in input text when you use the pre-trained model. Detects custom entities if you have a custom entity recognition model. When detecting named entities using the pre-trained model, use plain text as the…",
            ),
        ),
        reviewed_missing_binding(
            "DetectKeyPhrases",
            &["Text", "LanguageCode"],
            "Detects the key noun phrases found in the text.",
        ),
        reviewed_missing_binding(
            "DetectPiiEntities",
            &["Text", "LanguageCode"],
            "Inspects the input text for entities that contain personally identifiable information (PII) and returns information about them.",
        ),
        reviewed_missing_binding(
            "DetectSentiment",
            &["Text", "LanguageCode"],
            "Inspects text and returns an inference of the prevailing sentiment ( POSITIVE , NEUTRAL , MIXED , or NEGATIVE ).",
        ),
        reviewed_missing_binding(
            "DetectSyntax",
            &["Text", "LanguageCode"],
            "Inspects text for syntax and the part of speech of words in the document. For more information, see Syntax in the Comprehend Developer Guide.",
        ),
        reviewed_missing_binding(
            "DetectTargetedSentiment",
            &["Text", "LanguageCode"],
            "Inspects the input text and returns a sentiment analysis for each entity identified in the text. For more information about targeted sentiment, see Targeted sentiment in the Amazon Comprehend Developer Guide .",
        ),
        reviewed_missing_binding(
            "DetectToxicContent",
            &["TextSegments", "LanguageCode"],
            "Performs toxicity analysis on the list of text strings that you provide as input. The API response contains a results list that matches the size of the input list. For more information about toxicity detection, see Toxicity…",
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "ImportModel",
            &["SourceModelArn"],
            "Creates a new custom model that replicates a source custom model that you import. The source model can be in your Amazon Web Services account or another one. If the source model is in another Amazon Web Services account, then it…",
        ),
        (
            "ListDatasets",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: std::collections::BTreeMap::from([(
                    path("FlywheelArn")?,
                    Binding::From {
                        operation: name("ListFlywheels")?,
                        path: path("FlywheelArn")?,
                    },
                )]),
                queryable: vec![path("DatasetArn")?],
                ..super::regional_arn(
                    "DatasetPropertiesList",
                    "DatasetArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListDocumentClassificationJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..super::regional_arn(
                    "DocumentClassificationJobPropertiesList",
                    "JobArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListDocumentClassifierSummaries",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is DocumentClassifierSummariesList; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets a list of summaries of the document classifiers that you have created",
            ),
        ),
        (
            "ListDocumentClassifiers",
            OperationOverlay {
                queryable: vec![path("DocumentClassifierArn")?],
                ..super::regional_arn(
                    "DocumentClassifierPropertiesList",
                    "DocumentClassifierArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListDominantLanguageDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..super::regional_arn(
                    "DominantLanguageDetectionJobPropertiesList",
                    "JobArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListEndpoints",
            OperationOverlay {
                queryable: vec![path("EndpointArn")?],
                ..super::regional_arn(
                    "EndpointPropertiesList",
                    "EndpointArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListEntitiesDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..super::regional_arn(
                    "EntitiesDetectionJobPropertiesList",
                    "JobArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListEntityRecognizerSummaries",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is EntityRecognizerSummariesList; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets a list of summaries for the entity recognizers that you have created.",
            ),
        ),
        (
            "ListEntityRecognizers",
            OperationOverlay {
                queryable: vec![path("EntityRecognizerArn")?],
                ..super::regional_arn(
                    "EntityRecognizerPropertiesList",
                    "EntityRecognizerArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListEventsDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..super::regional_arn(
                    "EventsDetectionJobPropertiesList",
                    "JobArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        reviewed_missing_binding(
            "ListFlywheelIterationHistory",
            &["FlywheelArn"],
            "Information about the history of a flywheel iteration. For more information about flywheels, see Flywheel overview in the Amazon Comprehend Developer Guide .",
        ),
        (
            "ListFlywheels",
            OperationOverlay {
                queryable: vec![path("FlywheelArn")?],
                ..super::regional_arn(
                    "FlywheelSummaryList",
                    "FlywheelArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListKeyPhrasesDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..super::regional_arn(
                    "KeyPhrasesDetectionJobPropertiesList",
                    "JobArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListPiiEntitiesDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..super::regional_arn(
                    "PiiEntitiesDetectionJobPropertiesList",
                    "JobArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListSentimentDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..super::regional_arn(
                    "SentimentDetectionJobPropertiesList",
                    "JobArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["ResourceArn"],
            "Lists all tags associated with a given Amazon Comprehend resource.",
        ),
        (
            "ListTargetedSentimentDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..super::regional_arn(
                    "TargetedSentimentDetectionJobPropertiesList",
                    "JobArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListTopicsDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..super::regional_arn(
                    "TopicsDetectionJobPropertiesList",
                    "JobArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        reviewed_missing_binding(
            "PutResourcePolicy",
            &["ResourceArn", "ResourcePolicy"],
            "Attaches a resource-based policy to a custom model. You can use this policy to authorize an entity in another Amazon Web Services account to import the custom model, which replicates it in Amazon Comprehend in their account.",
        ),
        reviewed_missing_binding(
            "StartDocumentClassificationJob",
            &["InputDataConfig", "OutputDataConfig", "DataAccessRoleArn"],
            "Starts an asynchronous document classification job using a custom classification model. Use the DescribeDocumentClassificationJob operation to track the progress of the job.",
        ),
        reviewed_missing_binding(
            "StartDominantLanguageDetectionJob",
            &["InputDataConfig", "OutputDataConfig", "DataAccessRoleArn"],
            "Starts an asynchronous dominant language detection job for a collection of documents. Use the operation to track the status of a job.",
        ),
        reviewed_missing_binding(
            "StartEntitiesDetectionJob",
            &[
                "InputDataConfig",
                "OutputDataConfig",
                "DataAccessRoleArn",
                "LanguageCode",
            ],
            "Starts an asynchronous entity detection job for a collection of documents. Use the operation to track the status of a job. This API can be used for either standard entity detection or custom entity recognition. In order to be…",
        ),
        reviewed_missing_binding(
            "StartEventsDetectionJob",
            &[
                "InputDataConfig",
                "OutputDataConfig",
                "DataAccessRoleArn",
                "LanguageCode",
                "TargetEventTypes",
            ],
            "Starts an asynchronous event detection job for a collection of documents.",
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "StartFlywheelIteration",
            &["FlywheelArn"],
            "Start the flywheel iteration.This operation uses any new datasets to train a new model version. For more information about flywheels, see Flywheel overview in the Amazon Comprehend Developer Guide .",
        ),
        reviewed_missing_binding(
            "StartKeyPhrasesDetectionJob",
            &[
                "InputDataConfig",
                "OutputDataConfig",
                "DataAccessRoleArn",
                "LanguageCode",
            ],
            "Starts an asynchronous key phrase detection job for a collection of documents. Use the operation to track the status of a job.",
        ),
        reviewed_missing_binding(
            "StartPiiEntitiesDetectionJob",
            &[
                "InputDataConfig",
                "OutputDataConfig",
                "Mode",
                "DataAccessRoleArn",
                "LanguageCode",
            ],
            "Starts an asynchronous PII entity detection job for a collection of documents.",
        ),
        reviewed_missing_binding(
            "StartSentimentDetectionJob",
            &[
                "InputDataConfig",
                "OutputDataConfig",
                "DataAccessRoleArn",
                "LanguageCode",
            ],
            "Starts an asynchronous sentiment detection job for a collection of documents. Use the operation to track the status of a job.",
        ),
        reviewed_missing_binding(
            "StartTargetedSentimentDetectionJob",
            &[
                "InputDataConfig",
                "OutputDataConfig",
                "DataAccessRoleArn",
                "LanguageCode",
            ],
            "Starts an asynchronous targeted sentiment detection job for a collection of documents. Use the DescribeTargetedSentimentDetectionJob operation to track the status of a job.",
        ),
        reviewed_missing_binding(
            "StartTopicsDetectionJob",
            &["InputDataConfig", "OutputDataConfig", "DataAccessRoleArn"],
            "Starts an asynchronous topic detection job. Use the DescribeTopicDetectionJob operation to track the status of a job.",
        ),
        reviewed_missing_binding(
            "StopDominantLanguageDetectionJob",
            &["JobId"],
            "Stops a dominant language detection job in progress. If the job state is IN_PROGRESS the job is marked for termination and put into the STOP_REQUESTED state. If the job completes before it can be stopped, it is put into the…",
        ),
        reviewed_missing_binding(
            "StopEntitiesDetectionJob",
            &["JobId"],
            "Stops an entities detection job in progress. If the job state is IN_PROGRESS the job is marked for termination and put into the STOP_REQUESTED state. If the job completes before it can be stopped, it is put into the COMPLETED…",
        ),
        (
            "StopEventsDetectionJob",
            deferred_missing_binding(&["JobId"], "Stops an events detection job in progress."),
        ),
        reviewed_missing_binding(
            "StopKeyPhrasesDetectionJob",
            &["JobId"],
            "Stops a key phrases detection job in progress. If the job state is IN_PROGRESS the job is marked for termination and put into the STOP_REQUESTED state. If the job completes before it can be stopped, it is put into the COMPLETED…",
        ),
        reviewed_missing_binding(
            "StopPiiEntitiesDetectionJob",
            &["JobId"],
            "Stops a PII entities detection job in progress.",
        ),
        reviewed_missing_binding(
            "StopSentimentDetectionJob",
            &["JobId"],
            "Stops a sentiment detection job in progress. If the job state is IN_PROGRESS , the job is marked for termination and put into the STOP_REQUESTED state. If the job completes before it can be stopped, it is put into the COMPLETED…",
        ),
        reviewed_missing_binding(
            "StopTargetedSentimentDetectionJob",
            &["JobId"],
            "Stops a targeted sentiment detection job in progress. If the job state is IN_PROGRESS , the job is marked for termination and put into the STOP_REQUESTED state. If the job completes before it can be stopped, it is put into the…",
        ),
        reviewed_missing_binding(
            "StopTrainingDocumentClassifier",
            &["DocumentClassifierArn"],
            "Stops a document classifier training job while in progress. If the training job state is TRAINING , the job is marked for termination and put into the STOP_REQUESTED state. If the training job completes before it can be stopped,…",
        ),
        reviewed_missing_binding(
            "StopTrainingEntityRecognizer",
            &["EntityRecognizerArn"],
            "Stops an entity recognizer training job while in progress. If the training job state is TRAINING , the job is marked for termination and put into the STOP_REQUESTED state. If the training job completes before it can be stopped,…",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["ResourceArn", "Tags"],
            "Associates a specific tag with an Amazon Comprehend resource. A tag is a key-value pair that adds as a metadata to a resource used by Amazon Comprehend. For example, a tag with \"Sales\" as the key might be added to a resource to…",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["ResourceArn", "TagKeys"],
            "Removes a specific tag associated with an Amazon Comprehend resource.",
        ),
        reviewed_missing_binding(
            "UpdateEndpoint",
            &["EndpointArn"],
            "Updates information about the specified endpoint. For information about endpoints, see Managing endpoints .",
        ),
        reviewed_missing_binding(
            "UpdateFlywheel",
            &["FlywheelArn"],
            "Update the configuration information for an existing flywheel.",
        ),
    ])
}
