use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CancelTrainedModel",
            &["membershipIdentifier", "trainedModelArn"],
            "Submits a request to cancel the trained model job.",
        ),
        reviewed_missing_binding(
            "CancelTrainedModelInferenceJob",
            &["membershipIdentifier", "trainedModelInferenceJobArn"],
            "Submits a request to cancel a trained model inference job.",
        ),
        reviewed_missing_binding(
            "CreateAudienceModel",
            &["name", "trainingDatasetArn"],
            "Defines the information necessary to create an audience model. An audience model is a machine learning model that Clean Rooms ML trains to measure similarity between users. Clean Rooms ML manages training and storing the audience…",
        ),
        reviewed_missing_binding(
            "CreateConfiguredAudienceModel",
            &[
                "name",
                "audienceModelArn",
                "outputConfig",
                "sharedAudienceMetrics",
            ],
            "Defines the information necessary to create a configured audience model.",
        ),
        reviewed_missing_binding(
            "CreateConfiguredModelAlgorithm",
            &["name", "roleArn"],
            "Creates a configured model algorithm using a container image stored in an ECR repository.",
        ),
        reviewed_missing_binding(
            "CreateConfiguredModelAlgorithmAssociation",
            &[
                "membershipIdentifier",
                "configuredModelAlgorithmArn",
                "name",
            ],
            "Associates a configured model algorithm to a collaboration for use by any member of the collaboration.",
        ),
        reviewed_missing_binding(
            "CreateMLInputChannel",
            &[
                "membershipIdentifier",
                "configuredModelAlgorithmAssociations",
                "inputChannel",
                "name",
                "retentionInDays",
            ],
            "Provides the information to create an ML input channel. An ML input channel is the result of a query that can be used for ML modeling.",
        ),
        reviewed_missing_binding(
            "CreateTrainedModel",
            &[
                "membershipIdentifier",
                "name",
                "configuredModelAlgorithmAssociationArn",
                "resourceConfig",
                "dataChannels",
            ],
            "Creates a trained model from an associated configured model algorithm using data from any member of the collaboration.",
        ),
        reviewed_missing_binding(
            "CreateTrainingDataset",
            &["name", "roleArn", "trainingData"],
            "Defines the information necessary to create a training dataset. In Clean Rooms ML, the TrainingDataset is metadata that points to a Glue table, which is read only during AudienceModel creation.",
        ),
        reviewed_missing_binding(
            "DeleteAudienceGenerationJob",
            &["audienceGenerationJobArn"],
            "Deletes the specified audience generation job, and removes all data associated with the job.",
        ),
        reviewed_missing_binding(
            "DeleteAudienceModel",
            &["audienceModelArn"],
            "Specifies an audience model that you want to delete. You can't delete an audience model if there are any configured audience models that depend on the audience model.",
        ),
        reviewed_missing_binding(
            "DeleteConfiguredAudienceModel",
            &["configuredAudienceModelArn"],
            "Deletes the specified configured audience model. You can't delete a configured audience model if there are any lookalike models that use the configured audience model. If you delete a configured audience model, it will be removed…",
        ),
        reviewed_missing_binding(
            "DeleteConfiguredAudienceModelPolicy",
            &["configuredAudienceModelArn"],
            "Deletes the specified configured audience model policy.",
        ),
        reviewed_missing_binding(
            "DeleteConfiguredModelAlgorithm",
            &["configuredModelAlgorithmArn"],
            "Deletes a configured model algorithm.",
        ),
        reviewed_missing_binding(
            "DeleteConfiguredModelAlgorithmAssociation",
            &[
                "configuredModelAlgorithmAssociationArn",
                "membershipIdentifier",
            ],
            "Deletes a configured model algorithm association.",
        ),
        reviewed_missing_binding(
            "DeleteMLConfiguration",
            &["membershipIdentifier"],
            "Deletes a ML modeling configuration.",
        ),
        reviewed_missing_binding(
            "DeleteMLInputChannelData",
            &["mlInputChannelArn", "membershipIdentifier"],
            "Provides the information necessary to delete an ML input channel.",
        ),
        reviewed_missing_binding(
            "DeleteTrainedModelOutput",
            &["trainedModelArn", "membershipIdentifier"],
            "Deletes the model artifacts stored by the service.",
        ),
        reviewed_missing_binding(
            "DeleteTrainingDataset",
            &["trainingDatasetArn"],
            "Specifies a training dataset that you want to delete. You can't delete a training dataset if there are any audience models that depend on the training dataset. In Clean Rooms ML, the TrainingDataset is metadata that points to a…",
        ),
        reviewed_missing_binding(
            "GetAudienceGenerationJob",
            &["audienceGenerationJobArn"],
            "Returns information about an audience generation job.",
        ),
        reviewed_missing_binding(
            "GetAudienceModel",
            &["audienceModelArn"],
            "Returns information about an audience model",
        ),
        reviewed_missing_binding(
            "GetCollaborationConfiguredModelAlgorithmAssociation",
            &[
                "configuredModelAlgorithmAssociationArn",
                "collaborationIdentifier",
            ],
            "Returns information about the configured model algorithm association in a collaboration.",
        ),
        reviewed_missing_binding(
            "GetCollaborationMLInputChannel",
            &["mlInputChannelArn", "collaborationIdentifier"],
            "Returns information about a specific ML input channel in a collaboration.",
        ),
        reviewed_missing_binding(
            "GetCollaborationTrainedModel",
            &["trainedModelArn", "collaborationIdentifier"],
            "Returns information about a trained model in a collaboration.",
        ),
        reviewed_missing_binding(
            "GetConfiguredAudienceModel",
            &["configuredAudienceModelArn"],
            "Returns information about a specified configured audience model.",
        ),
        reviewed_missing_binding(
            "GetConfiguredAudienceModelPolicy",
            &["configuredAudienceModelArn"],
            "Returns information about a configured audience model policy.",
        ),
        reviewed_missing_binding(
            "GetConfiguredModelAlgorithm",
            &["configuredModelAlgorithmArn"],
            "Returns information about a configured model algorithm.",
        ),
        reviewed_missing_binding(
            "GetConfiguredModelAlgorithmAssociation",
            &[
                "configuredModelAlgorithmAssociationArn",
                "membershipIdentifier",
            ],
            "Returns information about a configured model algorithm association.",
        ),
        reviewed_missing_binding(
            "GetMLConfiguration",
            &["membershipIdentifier"],
            "Returns information about a specific ML configuration.",
        ),
        reviewed_missing_binding(
            "GetMLInputChannel",
            &["mlInputChannelArn", "membershipIdentifier"],
            "Returns information about an ML input channel.",
        ),
        reviewed_missing_binding(
            "GetTrainedModel",
            &["trainedModelArn", "membershipIdentifier"],
            "Returns information about a trained model.",
        ),
        reviewed_missing_binding(
            "GetTrainedModelInferenceJob",
            &["membershipIdentifier", "trainedModelInferenceJobArn"],
            "Returns information about a trained model inference job.",
        ),
        reviewed_missing_binding(
            "GetTrainingDataset",
            &["trainingDatasetArn"],
            "Returns information about a training dataset.",
        ),
        (
            "ListAudienceExportJobs",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is audienceExportJobs; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns a list of the audience export jobs.",
            ),
        ),
        (
            "ListAudienceGenerationJobs",
            OperationOverlay {
                queryable: vec![path("audienceGenerationJobArn")?],
                ..super::regional_arn(
                    "audienceGenerationJobs",
                    "audienceGenerationJobArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListAudienceModels",
            OperationOverlay {
                queryable: vec![path("audienceModelArn")?],
                ..super::regional_arn(
                    "audienceModels",
                    "audienceModelArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        reviewed_missing_binding(
            "ListCollaborationConfiguredModelAlgorithmAssociations",
            &["collaborationIdentifier"],
            "Returns a list of the configured model algorithm associations in a collaboration.",
        ),
        reviewed_missing_binding(
            "ListCollaborationMLInputChannels",
            &["collaborationIdentifier"],
            "Returns a list of the ML input channels in a collaboration.",
        ),
        reviewed_missing_binding(
            "ListCollaborationTrainedModelExportJobs",
            &["collaborationIdentifier", "trainedModelArn"],
            "Returns a list of the export jobs for a trained model in a collaboration.",
        ),
        reviewed_missing_binding(
            "ListCollaborationTrainedModelInferenceJobs",
            &["collaborationIdentifier"],
            "Returns a list of trained model inference jobs in a specified collaboration.",
        ),
        reviewed_missing_binding(
            "ListCollaborationTrainedModels",
            &["collaborationIdentifier"],
            "Returns a list of the trained models in a collaboration.",
        ),
        (
            "ListConfiguredAudienceModels",
            OperationOverlay {
                queryable: vec![path("configuredAudienceModelArn")?],
                ..super::regional_arn(
                    "configuredAudienceModels",
                    "configuredAudienceModelArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        (
            "ListConfiguredModelAlgorithmAssociations",
            deferred(
                "Requires membershipIdentifier, but CleanRoomsML has no callable same-service membership list; the identifier comes from Clean Rooms, and cross-service bindings are unsupported.",
            ),
        ),
        (
            "ListConfiguredModelAlgorithms",
            OperationOverlay {
                queryable: vec![path("configuredModelAlgorithmArn")?],
                ..super::regional_arn(
                    "configuredModelAlgorithms",
                    "configuredModelAlgorithmArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        (
            "ListMLInputChannels",
            deferred(
                "Requires membershipIdentifier, but CleanRoomsML has no callable same-service membership list; the identifier comes from Clean Rooms, and cross-service bindings are unsupported.",
            ),
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["resourceArn"],
            "Returns a list of tags for a provided resource.",
        ),
        reviewed_missing_binding(
            "ListTrainedModelInferenceJobs",
            &["membershipIdentifier"],
            "Returns a list of trained model inference jobs that match the request parameters.",
        ),
        reviewed_missing_binding(
            "ListTrainedModelVersions",
            &["membershipIdentifier", "trainedModelArn"],
            "Returns a list of trained model versions for a specified trained model. This operation allows you to view all versions of a trained model, including information about their status and creation details. You can use this to track…",
        ),
        (
            "ListTrainedModels",
            deferred(
                "Requires membershipIdentifier, but CleanRoomsML has no callable same-service membership list; the identifier comes from Clean Rooms, and cross-service bindings are unsupported.",
            ),
        ),
        (
            "ListTrainingDatasets",
            OperationOverlay {
                queryable: vec![path("trainingDatasetArn")?],
                ..super::regional_arn(
                    "trainingDatasets",
                    "trainingDatasetArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        reviewed_missing_binding(
            "PutConfiguredAudienceModelPolicy",
            &[
                "configuredAudienceModelArn",
                "configuredAudienceModelPolicy",
            ],
            "Create or update the resource policy for a configured audience model.",
        ),
        reviewed_missing_binding(
            "PutMLConfiguration",
            &["membershipIdentifier", "defaultOutputLocation"],
            "Assigns information about an ML configuration.",
        ),
        reviewed_missing_binding(
            "StartAudienceExportJob",
            &["name", "audienceGenerationJobArn", "audienceSize"],
            "Export an audience of a specified size after you have generated an audience.",
        ),
        reviewed_missing_binding(
            "StartAudienceGenerationJob",
            &["name", "configuredAudienceModelArn", "seedAudience"],
            "Information necessary to start the audience generation job.",
        ),
        reviewed_missing_binding(
            "StartTrainedModelExportJob",
            &[
                "name",
                "trainedModelArn",
                "membershipIdentifier",
                "outputConfiguration",
            ],
            "Provides the information necessary to start a trained model export job.",
        ),
        reviewed_missing_binding(
            "StartTrainedModelInferenceJob",
            &[
                "membershipIdentifier",
                "name",
                "trainedModelArn",
                "resourceConfig",
                "outputConfiguration",
                "dataSource",
            ],
            "Defines the information necessary to begin a trained model inference job.",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["resourceArn", "tags"],
            "Adds metadata tags to a specified resource.",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["resourceArn", "tagKeys"],
            "Removes metadata tags from a specified resource.",
        ),
        reviewed_missing_binding(
            "UpdateConfiguredAudienceModel",
            &["configuredAudienceModelArn"],
            "Provides the information necessary to update a configured audience model. Updates that impact audience generation jobs take effect when a new job starts, but do not impact currently running jobs.",
        ),
    ])
}
