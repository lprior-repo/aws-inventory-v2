use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CancelTrainedModel",
            deferred_missing_binding(
                &["membershipIdentifier", "trainedModelArn"],
                "Submits a request to cancel the trained model job.",
            ),
        ),
        (
            "CancelTrainedModelInferenceJob",
            deferred_missing_binding(
                &["membershipIdentifier", "trainedModelInferenceJobArn"],
                "Submits a request to cancel a trained model inference job.",
            ),
        ),
        (
            "CreateAudienceModel",
            deferred_missing_binding(
                &["name", "trainingDatasetArn"],
                "Defines the information necessary to create an audience model. An audience model is a machine learning model that Clean Rooms ML trains to measure similarity between users. Clean Rooms ML manages training and storing the audience…",
            ),
        ),
        (
            "CreateConfiguredAudienceModel",
            deferred_missing_binding(
                &[
                    "name",
                    "audienceModelArn",
                    "outputConfig",
                    "sharedAudienceMetrics",
                ],
                "Defines the information necessary to create a configured audience model.",
            ),
        ),
        (
            "CreateConfiguredModelAlgorithm",
            deferred_missing_binding(
                &["name", "roleArn"],
                "Creates a configured model algorithm using a container image stored in an ECR repository.",
            ),
        ),
        (
            "CreateConfiguredModelAlgorithmAssociation",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "configuredModelAlgorithmArn",
                    "name",
                ],
                "Associates a configured model algorithm to a collaboration for use by any member of the collaboration.",
            ),
        ),
        (
            "CreateMLInputChannel",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "configuredModelAlgorithmAssociations",
                    "inputChannel",
                    "name",
                    "retentionInDays",
                ],
                "Provides the information to create an ML input channel. An ML input channel is the result of a query that can be used for ML modeling.",
            ),
        ),
        (
            "CreateTrainedModel",
            deferred_missing_binding(
                &[
                    "membershipIdentifier",
                    "name",
                    "configuredModelAlgorithmAssociationArn",
                    "resourceConfig",
                    "dataChannels",
                ],
                "Creates a trained model from an associated configured model algorithm using data from any member of the collaboration.",
            ),
        ),
        (
            "CreateTrainingDataset",
            deferred_missing_binding(
                &["name", "roleArn", "trainingData"],
                "Defines the information necessary to create a training dataset. In Clean Rooms ML, the TrainingDataset is metadata that points to a Glue table, which is read only during AudienceModel creation.",
            ),
        ),
        (
            "DeleteAudienceGenerationJob",
            deferred_missing_binding(
                &["audienceGenerationJobArn"],
                "Deletes the specified audience generation job, and removes all data associated with the job.",
            ),
        ),
        (
            "DeleteAudienceModel",
            deferred_missing_binding(
                &["audienceModelArn"],
                "Specifies an audience model that you want to delete. You can't delete an audience model if there are any configured audience models that depend on the audience model.",
            ),
        ),
        (
            "DeleteConfiguredAudienceModel",
            deferred_missing_binding(
                &["configuredAudienceModelArn"],
                "Deletes the specified configured audience model. You can't delete a configured audience model if there are any lookalike models that use the configured audience model. If you delete a configured audience model, it will be removed…",
            ),
        ),
        (
            "DeleteConfiguredAudienceModelPolicy",
            deferred_missing_binding(
                &["configuredAudienceModelArn"],
                "Deletes the specified configured audience model policy.",
            ),
        ),
        (
            "DeleteConfiguredModelAlgorithm",
            deferred_missing_binding(
                &["configuredModelAlgorithmArn"],
                "Deletes a configured model algorithm.",
            ),
        ),
        (
            "DeleteConfiguredModelAlgorithmAssociation",
            deferred_missing_binding(
                &[
                    "configuredModelAlgorithmAssociationArn",
                    "membershipIdentifier",
                ],
                "Deletes a configured model algorithm association.",
            ),
        ),
        (
            "DeleteMLConfiguration",
            deferred_missing_binding(
                &["membershipIdentifier"],
                "Deletes a ML modeling configuration.",
            ),
        ),
        (
            "DeleteMLInputChannelData",
            deferred_missing_binding(
                &["mlInputChannelArn", "membershipIdentifier"],
                "Provides the information necessary to delete an ML input channel.",
            ),
        ),
        (
            "DeleteTrainedModelOutput",
            deferred_missing_binding(
                &["trainedModelArn", "membershipIdentifier"],
                "Deletes the model artifacts stored by the service.",
            ),
        ),
        (
            "DeleteTrainingDataset",
            deferred_missing_binding(
                &["trainingDatasetArn"],
                "Specifies a training dataset that you want to delete. You can't delete a training dataset if there are any audience models that depend on the training dataset. In Clean Rooms ML, the TrainingDataset is metadata that points to a…",
            ),
        ),
        (
            "GetAudienceGenerationJob",
            deferred_missing_binding(
                &["audienceGenerationJobArn"],
                "Returns information about an audience generation job.",
            ),
        ),
        (
            "GetAudienceModel",
            deferred_missing_binding(
                &["audienceModelArn"],
                "Returns information about an audience model",
            ),
        ),
        (
            "GetCollaborationConfiguredModelAlgorithmAssociation",
            deferred_missing_binding(
                &[
                    "configuredModelAlgorithmAssociationArn",
                    "collaborationIdentifier",
                ],
                "Returns information about the configured model algorithm association in a collaboration.",
            ),
        ),
        (
            "GetCollaborationMLInputChannel",
            deferred_missing_binding(
                &["mlInputChannelArn", "collaborationIdentifier"],
                "Returns information about a specific ML input channel in a collaboration.",
            ),
        ),
        (
            "GetCollaborationTrainedModel",
            deferred_missing_binding(
                &["trainedModelArn", "collaborationIdentifier"],
                "Returns information about a trained model in a collaboration.",
            ),
        ),
        (
            "GetConfiguredAudienceModel",
            deferred_missing_binding(
                &["configuredAudienceModelArn"],
                "Returns information about a specified configured audience model.",
            ),
        ),
        (
            "GetConfiguredAudienceModelPolicy",
            deferred_missing_binding(
                &["configuredAudienceModelArn"],
                "Returns information about a configured audience model policy.",
            ),
        ),
        (
            "GetConfiguredModelAlgorithm",
            deferred_missing_binding(
                &["configuredModelAlgorithmArn"],
                "Returns information about a configured model algorithm.",
            ),
        ),
        (
            "GetConfiguredModelAlgorithmAssociation",
            deferred_missing_binding(
                &[
                    "configuredModelAlgorithmAssociationArn",
                    "membershipIdentifier",
                ],
                "Returns information about a configured model algorithm association.",
            ),
        ),
        (
            "GetMLConfiguration",
            deferred_missing_binding(
                &["membershipIdentifier"],
                "Returns information about a specific ML configuration.",
            ),
        ),
        (
            "GetMLInputChannel",
            deferred_missing_binding(
                &["mlInputChannelArn", "membershipIdentifier"],
                "Returns information about an ML input channel.",
            ),
        ),
        (
            "GetTrainedModel",
            deferred_missing_binding(
                &["trainedModelArn", "membershipIdentifier"],
                "Returns information about a trained model.",
            ),
        ),
        (
            "GetTrainedModelInferenceJob",
            deferred_missing_binding(
                &["membershipIdentifier", "trainedModelInferenceJobArn"],
                "Returns information about a trained model inference job.",
            ),
        ),
        (
            "GetTrainingDataset",
            deferred_missing_binding(
                &["trainingDatasetArn"],
                "Returns information about a training dataset.",
            ),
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
                ..read(
                    "audienceGenerationJobs",
                    Identity::Arn(path("audienceGenerationJobArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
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
                ..read(
                    "audienceModels",
                    Identity::Arn(path("audienceModelArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListCollaborationConfiguredModelAlgorithmAssociations",
            deferred_missing_binding(
                &["collaborationIdentifier"],
                "Returns a list of the configured model algorithm associations in a collaboration.",
            ),
        ),
        (
            "ListCollaborationMLInputChannels",
            deferred_missing_binding(
                &["collaborationIdentifier"],
                "Returns a list of the ML input channels in a collaboration.",
            ),
        ),
        (
            "ListCollaborationTrainedModelExportJobs",
            deferred_missing_binding(
                &["collaborationIdentifier", "trainedModelArn"],
                "Returns a list of the export jobs for a trained model in a collaboration.",
            ),
        ),
        (
            "ListCollaborationTrainedModelInferenceJobs",
            deferred_missing_binding(
                &["collaborationIdentifier"],
                "Returns a list of trained model inference jobs in a specified collaboration.",
            ),
        ),
        (
            "ListCollaborationTrainedModels",
            deferred_missing_binding(
                &["collaborationIdentifier"],
                "Returns a list of the trained models in a collaboration.",
            ),
        ),
        (
            "ListConfiguredAudienceModels",
            OperationOverlay {
                queryable: vec![path("configuredAudienceModelArn")?],
                ..read(
                    "configuredAudienceModels",
                    Identity::Arn(path("configuredAudienceModelArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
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
                ..read(
                    "configuredModelAlgorithms",
                    Identity::Arn(path("configuredModelAlgorithmArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListMLInputChannels",
            deferred(
                "Requires membershipIdentifier, but CleanRoomsML has no callable same-service membership list; the identifier comes from Clean Rooms, and cross-service bindings are unsupported.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Returns a list of tags for a provided resource.",
            ),
        ),
        (
            "ListTrainedModelInferenceJobs",
            deferred_missing_binding(
                &["membershipIdentifier"],
                "Returns a list of trained model inference jobs that match the request parameters.",
            ),
        ),
        (
            "ListTrainedModelVersions",
            deferred_missing_binding(
                &["membershipIdentifier", "trainedModelArn"],
                "Returns a list of trained model versions for a specified trained model. This operation allows you to view all versions of a trained model, including information about their status and creation details. You can use this to track…",
            ),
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
                ..read(
                    "trainingDatasets",
                    Identity::Arn(path("trainingDatasetArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "PutConfiguredAudienceModelPolicy",
            deferred_missing_binding(
                &[
                    "configuredAudienceModelArn",
                    "configuredAudienceModelPolicy",
                ],
                "Create or update the resource policy for a configured audience model.",
            ),
        ),
        (
            "PutMLConfiguration",
            deferred_missing_binding(
                &["membershipIdentifier", "defaultOutputLocation"],
                "Assigns information about an ML configuration.",
            ),
        ),
        (
            "StartAudienceExportJob",
            deferred_missing_binding(
                &["name", "audienceGenerationJobArn", "audienceSize"],
                "Export an audience of a specified size after you have generated an audience.",
            ),
        ),
        (
            "StartAudienceGenerationJob",
            deferred_missing_binding(
                &["name", "configuredAudienceModelArn", "seedAudience"],
                "Information necessary to start the audience generation job.",
            ),
        ),
        (
            "StartTrainedModelExportJob",
            deferred_missing_binding(
                &[
                    "name",
                    "trainedModelArn",
                    "membershipIdentifier",
                    "outputConfiguration",
                ],
                "Provides the information necessary to start a trained model export job.",
            ),
        ),
        (
            "StartTrainedModelInferenceJob",
            deferred_missing_binding(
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
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Adds metadata tags to a specified resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes metadata tags from a specified resource.",
            ),
        ),
        (
            "UpdateConfiguredAudienceModel",
            deferred_missing_binding(
                &["configuredAudienceModelArn"],
                "Provides the information necessary to update a configured audience model. Updates that impact audience generation jobs take effect when a new job starts, but do not impact currently running jobs.",
            ),
        ),
    ])
}
