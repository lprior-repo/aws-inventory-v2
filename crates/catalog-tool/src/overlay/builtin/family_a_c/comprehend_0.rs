use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchDetectDominantLanguage",
            deferred_missing_binding(
                &["TextList"],
                "Determines the dominant language of the input text for a batch of documents. For a list of languages that Amazon Comprehend can detect, see Amazon Comprehend Supported Languages .",
            ),
        ),
        (
            "BatchDetectEntities",
            deferred_missing_binding(
                &["TextList", "LanguageCode"],
                "Inspects the text of a batch of documents for named entities and returns information about them. For more information about named entities, see Entities in the Comprehend Developer Guide.",
            ),
        ),
        (
            "BatchDetectKeyPhrases",
            deferred_missing_binding(
                &["TextList", "LanguageCode"],
                "Detects the key noun phrases found in a batch of documents.",
            ),
        ),
        (
            "BatchDetectSentiment",
            deferred_missing_binding(
                &["TextList", "LanguageCode"],
                "Inspects a batch of documents and returns an inference of the prevailing sentiment, POSITIVE , NEUTRAL , MIXED , or NEGATIVE , in each one.",
            ),
        ),
        (
            "BatchDetectSyntax",
            deferred_missing_binding(
                &["TextList", "LanguageCode"],
                "Inspects the text of a batch of documents for the syntax and part of speech of the words in the document and returns information about them. For more information, see Syntax in the Comprehend Developer Guide.",
            ),
        ),
        (
            "BatchDetectTargetedSentiment",
            deferred_missing_binding(
                &["TextList", "LanguageCode"],
                "Inspects a batch of documents and returns a sentiment analysis for each entity identified in the documents. For more information about targeted sentiment, see Targeted sentiment in the Amazon Comprehend Developer Guide .",
            ),
        ),
        (
            "ClassifyDocument",
            deferred_missing_binding(
                &["EndpointArn"],
                "Creates a classification request to analyze a single document in real-time. ClassifyDocument supports the following model types: Custom classifier - a custom model that you have created and trained. For input, you can provide…",
            ),
        ),
        (
            "ContainsPiiEntities",
            deferred_missing_binding(
                &["Text", "LanguageCode"],
                "Analyzes input text for the presence of personally identifiable information (PII) and returns the labels of identified PII entity types such as name, address, bank account number, or phone number.",
            ),
        ),
        (
            "CreateDataset",
            deferred_missing_binding(
                &["FlywheelArn", "DatasetName", "InputDataConfig"],
                "Creates a dataset to upload training or test data for a model associated with a flywheel. For more information about datasets, see Flywheel overview in the Amazon Comprehend Developer Guide .",
            ),
        ),
        (
            "CreateDocumentClassifier",
            deferred_missing_binding(
                &[
                    "DocumentClassifierName",
                    "DataAccessRoleArn",
                    "InputDataConfig",
                    "LanguageCode",
                ],
                "Creates a new document classifier that you can use to categorize documents. To create a classifier, you provide a set of training documents that are labeled with the categories that you want to use. For more information, see…",
            ),
        ),
        (
            "CreateEndpoint",
            deferred_missing_binding(
                &["EndpointName", "DesiredInferenceUnits"],
                "Creates a model-specific endpoint for synchronous inference for a previously trained custom model For information about endpoints, see Managing endpoints .",
            ),
        ),
        (
            "CreateEntityRecognizer",
            deferred_missing_binding(
                &[
                    "RecognizerName",
                    "DataAccessRoleArn",
                    "InputDataConfig",
                    "LanguageCode",
                ],
                "Creates an entity recognizer using submitted files. After your CreateEntityRecognizer request is submitted, you can check job status using the DescribeEntityRecognizer API.",
            ),
        ),
        (
            "CreateFlywheel",
            deferred_missing_binding(
                &["FlywheelName", "DataAccessRoleArn", "DataLakeS3Uri"],
                "A flywheel is an Amazon Web Services resource that orchestrates the ongoing training of a model for custom classification or custom entity recognition. You can create a flywheel to start with an existing trained model, or…",
            ),
        ),
        (
            "DeleteDocumentClassifier",
            deferred_missing_binding(
                &["DocumentClassifierArn"],
                "Deletes a previously created document classifier Only those classifiers that are in terminated states (IN_ERROR, TRAINED) will be deleted. If an active inference job is using the model, a ResourceInUseException will be returned.…",
            ),
        ),
        (
            "DeleteEndpoint",
            deferred_missing_binding(
                &["EndpointArn"],
                "Deletes a model-specific endpoint for a previously-trained custom model. All endpoints must be deleted in order for the model to be deleted. For information about endpoints, see Managing endpoints .",
            ),
        ),
        (
            "DeleteEntityRecognizer",
            deferred_missing_binding(
                &["EntityRecognizerArn"],
                "Deletes an entity recognizer. Only those recognizers that are in terminated states (IN_ERROR, TRAINED) will be deleted. If an active inference job is using the model, a ResourceInUseException will be returned. This is an…",
            ),
        ),
        (
            "DeleteFlywheel",
            deferred_missing_binding(
                &["FlywheelArn"],
                "Deletes a flywheel. When you delete the flywheel, Amazon Comprehend does not delete the data lake or the model associated with the flywheel. For more information about flywheels, see Flywheel overview in the Amazon Comprehend…",
            ),
        ),
        (
            "DeleteResourcePolicy",
            deferred_missing_binding(
                &["ResourceArn"],
                "Deletes a resource-based policy that is attached to a custom model.",
            ),
        ),
        (
            "DescribeDataset",
            deferred_missing_binding(
                &["DatasetArn"],
                "Returns information about the dataset that you specify. For more information about datasets, see Flywheel overview in the Amazon Comprehend Developer Guide .",
            ),
        ),
        (
            "DescribeDocumentClassificationJob",
            deferred_missing_binding(
                &["JobId"],
                "Gets the properties associated with a document classification job. Use this operation to get the status of a classification job.",
            ),
        ),
        (
            "DescribeDocumentClassifier",
            deferred_missing_binding(
                &["DocumentClassifierArn"],
                "Gets the properties associated with a document classifier.",
            ),
        ),
        (
            "DescribeDominantLanguageDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Gets the properties associated with a dominant language detection job. Use this operation to get the status of a detection job.",
            ),
        ),
        (
            "DescribeEndpoint",
            deferred_missing_binding(
                &["EndpointArn"],
                "Gets the properties associated with a specific endpoint. Use this operation to get the status of an endpoint. For information about endpoints, see Managing endpoints .",
            ),
        ),
        (
            "DescribeEntitiesDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Gets the properties associated with an entities detection job. Use this operation to get the status of a detection job.",
            ),
        ),
        (
            "DescribeEntityRecognizer",
            deferred_missing_binding(
                &["EntityRecognizerArn"],
                "Provides details about an entity recognizer including status, S3 buckets containing training data, recognizer metadata, metrics, and so on.",
            ),
        ),
        (
            "DescribeEventsDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Gets the status and details of an events detection job.",
            ),
        ),
        (
            "DescribeFlywheel",
            deferred_missing_binding(
                &["FlywheelArn"],
                "Provides configuration information about the flywheel. For more information about flywheels, see Flywheel overview in the Amazon Comprehend Developer Guide .",
            ),
        ),
        (
            "DescribeFlywheelIteration",
            deferred_missing_binding(
                &["FlywheelArn", "FlywheelIterationId"],
                "Retrieve the configuration properties of a flywheel iteration. For more information about flywheels, see Flywheel overview in the Amazon Comprehend Developer Guide .",
            ),
        ),
        (
            "DescribeKeyPhrasesDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Gets the properties associated with a key phrases detection job. Use this operation to get the status of a detection job.",
            ),
        ),
        (
            "DescribePiiEntitiesDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Gets the properties associated with a PII entities detection job. For example, you can use this operation to get the job status.",
            ),
        ),
        (
            "DescribeResourcePolicy",
            deferred_missing_binding(
                &["ResourceArn"],
                "Gets the details of a resource-based policy that is attached to a custom model, including the JSON body of the policy.",
            ),
        ),
        (
            "DescribeSentimentDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Gets the properties associated with a sentiment detection job. Use this operation to get the status of a detection job.",
            ),
        ),
        (
            "DescribeTargetedSentimentDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Gets the properties associated with a targeted sentiment detection job. Use this operation to get the status of the job.",
            ),
        ),
        (
            "DescribeTopicsDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Gets the properties associated with a topic detection job. Use this operation to get the status of a detection job.",
            ),
        ),
        (
            "DetectDominantLanguage",
            deferred_missing_binding(
                &["Text"],
                "Determines the dominant language of the input text. For a list of languages that Amazon Comprehend can detect, see Amazon Comprehend Supported Languages .",
            ),
        ),
        (
            "DetectEntities",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Entities, DocumentMetadata, DocumentType, Blocks, Errors; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Detects named entities in input text when you use the pre-trained model. Detects custom entities if you have a custom entity recognition model. When detecting named entities using the pre-trained model, use plain text as the…",
            ),
        ),
        (
            "DetectKeyPhrases",
            deferred_missing_binding(
                &["Text", "LanguageCode"],
                "Detects the key noun phrases found in the text.",
            ),
        ),
        (
            "DetectPiiEntities",
            deferred_missing_binding(
                &["Text", "LanguageCode"],
                "Inspects the input text for entities that contain personally identifiable information (PII) and returns information about them.",
            ),
        ),
        (
            "DetectSentiment",
            deferred_missing_binding(
                &["Text", "LanguageCode"],
                "Inspects text and returns an inference of the prevailing sentiment ( POSITIVE , NEUTRAL , MIXED , or NEGATIVE ).",
            ),
        ),
        (
            "DetectSyntax",
            deferred_missing_binding(
                &["Text", "LanguageCode"],
                "Inspects text for syntax and the part of speech of words in the document. For more information, see Syntax in the Comprehend Developer Guide.",
            ),
        ),
        (
            "DetectTargetedSentiment",
            deferred_missing_binding(
                &["Text", "LanguageCode"],
                "Inspects the input text and returns a sentiment analysis for each entity identified in the text. For more information about targeted sentiment, see Targeted sentiment in the Amazon Comprehend Developer Guide .",
            ),
        ),
        (
            "DetectToxicContent",
            deferred_missing_binding(
                &["TextSegments", "LanguageCode"],
                "Performs toxicity analysis on the list of text strings that you provide as input. The API response contains a results list that matches the size of the input list. For more information about toxicity detection, see Toxicity…",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ImportModel",
            deferred_missing_binding(
                &["SourceModelArn"],
                "Creates a new custom model that replicates a source custom model that you import. The source model can be in your Amazon Web Services account or another one. If the source model is in another Amazon Web Services account, then it…",
            ),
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
                ..read(
                    "DatasetPropertiesList",
                    Identity::Arn(path("DatasetArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListDocumentClassificationJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..read(
                    "DocumentClassificationJobPropertiesList",
                    Identity::Arn(path("JobArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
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
                ..read(
                    "DocumentClassifierPropertiesList",
                    Identity::Arn(path("DocumentClassifierArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListDominantLanguageDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..read(
                    "DominantLanguageDetectionJobPropertiesList",
                    Identity::Arn(path("JobArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListEndpoints",
            OperationOverlay {
                queryable: vec![path("EndpointArn")?],
                ..read(
                    "EndpointPropertiesList",
                    Identity::Arn(path("EndpointArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListEntitiesDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..read(
                    "EntitiesDetectionJobPropertiesList",
                    Identity::Arn(path("JobArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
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
                ..read(
                    "EntityRecognizerPropertiesList",
                    Identity::Arn(path("EntityRecognizerArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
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
                ..read(
                    "EventsDetectionJobPropertiesList",
                    Identity::Arn(path("JobArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListFlywheelIterationHistory",
            deferred_missing_binding(
                &["FlywheelArn"],
                "Information about the history of a flywheel iteration. For more information about flywheels, see Flywheel overview in the Amazon Comprehend Developer Guide .",
            ),
        ),
        (
            "ListFlywheels",
            OperationOverlay {
                queryable: vec![path("FlywheelArn")?],
                ..read(
                    "FlywheelSummaryList",
                    Identity::Arn(path("FlywheelArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListKeyPhrasesDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..read(
                    "KeyPhrasesDetectionJobPropertiesList",
                    Identity::Arn(path("JobArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListPiiEntitiesDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..read(
                    "PiiEntitiesDetectionJobPropertiesList",
                    Identity::Arn(path("JobArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListSentimentDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..read(
                    "SentimentDetectionJobPropertiesList",
                    Identity::Arn(path("JobArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "Lists all tags associated with a given Amazon Comprehend resource.",
            ),
        ),
        (
            "ListTargetedSentimentDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..read(
                    "TargetedSentimentDetectionJobPropertiesList",
                    Identity::Arn(path("JobArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTopicsDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobArn")?],
                ..read(
                    "TopicsDetectionJobPropertiesList",
                    Identity::Arn(path("JobArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "PutResourcePolicy",
            deferred_missing_binding(
                &["ResourceArn", "ResourcePolicy"],
                "Attaches a resource-based policy to a custom model. You can use this policy to authorize an entity in another Amazon Web Services account to import the custom model, which replicates it in Amazon Comprehend in their account.",
            ),
        ),
        (
            "StartDocumentClassificationJob",
            deferred_missing_binding(
                &["InputDataConfig", "OutputDataConfig", "DataAccessRoleArn"],
                "Starts an asynchronous document classification job using a custom classification model. Use the DescribeDocumentClassificationJob operation to track the progress of the job.",
            ),
        ),
        (
            "StartDominantLanguageDetectionJob",
            deferred_missing_binding(
                &["InputDataConfig", "OutputDataConfig", "DataAccessRoleArn"],
                "Starts an asynchronous dominant language detection job for a collection of documents. Use the operation to track the status of a job.",
            ),
        ),
        (
            "StartEntitiesDetectionJob",
            deferred_missing_binding(
                &[
                    "InputDataConfig",
                    "OutputDataConfig",
                    "DataAccessRoleArn",
                    "LanguageCode",
                ],
                "Starts an asynchronous entity detection job for a collection of documents. Use the operation to track the status of a job. This API can be used for either standard entity detection or custom entity recognition. In order to be…",
            ),
        ),
        (
            "StartEventsDetectionJob",
            deferred_missing_binding(
                &[
                    "InputDataConfig",
                    "OutputDataConfig",
                    "DataAccessRoleArn",
                    "LanguageCode",
                    "TargetEventTypes",
                ],
                "Starts an asynchronous event detection job for a collection of documents.",
            ),
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "StartFlywheelIteration",
            deferred_missing_binding(
                &["FlywheelArn"],
                "Start the flywheel iteration.This operation uses any new datasets to train a new model version. For more information about flywheels, see Flywheel overview in the Amazon Comprehend Developer Guide .",
            ),
        ),
        (
            "StartKeyPhrasesDetectionJob",
            deferred_missing_binding(
                &[
                    "InputDataConfig",
                    "OutputDataConfig",
                    "DataAccessRoleArn",
                    "LanguageCode",
                ],
                "Starts an asynchronous key phrase detection job for a collection of documents. Use the operation to track the status of a job.",
            ),
        ),
        (
            "StartPiiEntitiesDetectionJob",
            deferred_missing_binding(
                &[
                    "InputDataConfig",
                    "OutputDataConfig",
                    "Mode",
                    "DataAccessRoleArn",
                    "LanguageCode",
                ],
                "Starts an asynchronous PII entity detection job for a collection of documents.",
            ),
        ),
        (
            "StartSentimentDetectionJob",
            deferred_missing_binding(
                &[
                    "InputDataConfig",
                    "OutputDataConfig",
                    "DataAccessRoleArn",
                    "LanguageCode",
                ],
                "Starts an asynchronous sentiment detection job for a collection of documents. Use the operation to track the status of a job.",
            ),
        ),
        (
            "StartTargetedSentimentDetectionJob",
            deferred_missing_binding(
                &[
                    "InputDataConfig",
                    "OutputDataConfig",
                    "DataAccessRoleArn",
                    "LanguageCode",
                ],
                "Starts an asynchronous targeted sentiment detection job for a collection of documents. Use the DescribeTargetedSentimentDetectionJob operation to track the status of a job.",
            ),
        ),
        (
            "StartTopicsDetectionJob",
            deferred_missing_binding(
                &["InputDataConfig", "OutputDataConfig", "DataAccessRoleArn"],
                "Starts an asynchronous topic detection job. Use the DescribeTopicDetectionJob operation to track the status of a job.",
            ),
        ),
        (
            "StopDominantLanguageDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Stops a dominant language detection job in progress. If the job state is IN_PROGRESS the job is marked for termination and put into the STOP_REQUESTED state. If the job completes before it can be stopped, it is put into the…",
            ),
        ),
        (
            "StopEntitiesDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Stops an entities detection job in progress. If the job state is IN_PROGRESS the job is marked for termination and put into the STOP_REQUESTED state. If the job completes before it can be stopped, it is put into the COMPLETED…",
            ),
        ),
        (
            "StopEventsDetectionJob",
            deferred_missing_binding(&["JobId"], "Stops an events detection job in progress."),
        ),
        (
            "StopKeyPhrasesDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Stops a key phrases detection job in progress. If the job state is IN_PROGRESS the job is marked for termination and put into the STOP_REQUESTED state. If the job completes before it can be stopped, it is put into the COMPLETED…",
            ),
        ),
        (
            "StopPiiEntitiesDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Stops a PII entities detection job in progress.",
            ),
        ),
        (
            "StopSentimentDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Stops a sentiment detection job in progress. If the job state is IN_PROGRESS , the job is marked for termination and put into the STOP_REQUESTED state. If the job completes before it can be stopped, it is put into the COMPLETED…",
            ),
        ),
        (
            "StopTargetedSentimentDetectionJob",
            deferred_missing_binding(
                &["JobId"],
                "Stops a targeted sentiment detection job in progress. If the job state is IN_PROGRESS , the job is marked for termination and put into the STOP_REQUESTED state. If the job completes before it can be stopped, it is put into the…",
            ),
        ),
        (
            "StopTrainingDocumentClassifier",
            deferred_missing_binding(
                &["DocumentClassifierArn"],
                "Stops a document classifier training job while in progress. If the training job state is TRAINING , the job is marked for termination and put into the STOP_REQUESTED state. If the training job completes before it can be stopped,…",
            ),
        ),
        (
            "StopTrainingEntityRecognizer",
            deferred_missing_binding(
                &["EntityRecognizerArn"],
                "Stops an entity recognizer training job while in progress. If the training job state is TRAINING , the job is marked for termination and put into the STOP_REQUESTED state. If the training job completes before it can be stopped,…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "Tags"],
                "Associates a specific tag with an Amazon Comprehend resource. A tag is a key-value pair that adds as a metadata to a resource used by Amazon Comprehend. For example, a tag with \"Sales\" as the key might be added to a resource to…",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceArn", "TagKeys"],
                "Removes a specific tag associated with an Amazon Comprehend resource.",
            ),
        ),
        (
            "UpdateEndpoint",
            deferred_missing_binding(
                &["EndpointArn"],
                "Updates information about the specified endpoint. For information about endpoints, see Managing endpoints .",
            ),
        ),
        (
            "UpdateFlywheel",
            deferred_missing_binding(
                &["FlywheelArn"],
                "Update the configuration information for an existing flywheel.",
            ),
        ),
    ])
}
