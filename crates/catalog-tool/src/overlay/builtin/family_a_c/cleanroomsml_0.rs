use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![arn_listing(
        "ListAudienceGenerationJobs",
        "audienceGenerationJobs",
        "audienceGenerationJobArn",
        "nextToken",
    )?])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing(
            "ListAudienceModels",
            "audienceModels",
            "audienceModelArn",
            "nextToken",
        )?,
        arn_listing(
            "ListConfiguredAudienceModels",
            "configuredAudienceModels",
            "configuredAudienceModelArn",
            "nextToken",
        )?,
        (
            "ListConfiguredModelAlgorithmAssociations",
            deferred(
                "Requires membershipIdentifier, but CleanRoomsML has no callable same-service membership list; the identifier comes from Clean Rooms, and cross-service bindings are unsupported.",
            ),
        ),
        arn_listing(
            "ListConfiguredModelAlgorithms",
            "configuredModelAlgorithms",
            "configuredModelAlgorithmArn",
            "nextToken",
        )?,
        (
            "ListMLInputChannels",
            deferred(
                "Requires membershipIdentifier, but CleanRoomsML has no callable same-service membership list; the identifier comes from Clean Rooms, and cross-service bindings are unsupported.",
            ),
        ),
        (
            "ListTrainedModels",
            deferred(
                "Requires membershipIdentifier, but CleanRoomsML has no callable same-service membership list; the identifier comes from Clean Rooms, and cross-service bindings are unsupported.",
            ),
        ),
        arn_listing(
            "ListTrainingDatasets",
            "trainingDatasets",
            "trainingDatasetArn",
            "nextToken",
        )?,
    ])
}

reviewed_deferrals! {
    "CancelTrainedModel" => Requires(&["membershipIdentifier", "trainedModelArn"], "Submits a request to cancel the trained model job."),
    "CancelTrainedModelInferenceJob" => Requires(&["membershipIdentifier", "trainedModelInferenceJobArn"], "Submits a request to cancel a trained model inference job."),
    "CreateAudienceModel" => Requires(&["name", "trainingDatasetArn"], "Defines the information necessary to create an audience model. An audience model is a machine learning model that Clean Rooms ML trains to measure similarity between users. Clean Rooms ML manages training and storing the audience…"),
    "CreateConfiguredAudienceModel" => Requires(&["name", "audienceModelArn", "outputConfig", "sharedAudienceMetrics"], "Defines the information necessary to create a configured audience model."),
    "CreateConfiguredModelAlgorithm" => Requires(&["name", "roleArn"], "Creates a configured model algorithm using a container image stored in an ECR repository."),
    "CreateConfiguredModelAlgorithmAssociation" => Requires(&["membershipIdentifier", "configuredModelAlgorithmArn", "name"], "Associates a configured model algorithm to a collaboration for use by any member of the collaboration."),
    "CreateMLInputChannel" => Requires(&["membershipIdentifier", "configuredModelAlgorithmAssociations", "inputChannel", "name", "retentionInDays"], "Provides the information to create an ML input channel. An ML input channel is the result of a query that can be used for ML modeling."),
    "CreateTrainedModel" => Requires(&["membershipIdentifier", "name", "configuredModelAlgorithmAssociationArn", "resourceConfig", "dataChannels"], "Creates a trained model from an associated configured model algorithm using data from any member of the collaboration."),
    "CreateTrainingDataset" => Requires(&["name", "roleArn", "trainingData"], "Defines the information necessary to create a training dataset. In Clean Rooms ML, the TrainingDataset is metadata that points to a Glue table, which is read only during AudienceModel creation."),
    "DeleteAudienceGenerationJob" => Requires(&["audienceGenerationJobArn"], "Deletes the specified audience generation job, and removes all data associated with the job."),
    "DeleteAudienceModel" => Requires(&["audienceModelArn"], "Specifies an audience model that you want to delete. You can't delete an audience model if there are any configured audience models that depend on the audience model."),
    "DeleteConfiguredAudienceModel" => Requires(&["configuredAudienceModelArn"], "Deletes the specified configured audience model. You can't delete a configured audience model if there are any lookalike models that use the configured audience model. If you delete a configured audience model, it will be removed…"),
    "DeleteConfiguredAudienceModelPolicy" => Requires(&["configuredAudienceModelArn"], "Deletes the specified configured audience model policy."),
    "DeleteConfiguredModelAlgorithm" => Requires(&["configuredModelAlgorithmArn"], "Deletes a configured model algorithm."),
    "DeleteConfiguredModelAlgorithmAssociation" => Requires(&["configuredModelAlgorithmAssociationArn", "membershipIdentifier"], "Deletes a configured model algorithm association."),
    "DeleteMLConfiguration" => Requires(&["membershipIdentifier"], "Deletes a ML modeling configuration."),
    "DeleteMLInputChannelData" => Requires(&["mlInputChannelArn", "membershipIdentifier"], "Provides the information necessary to delete an ML input channel."),
    "DeleteTrainedModelOutput" => Requires(&["trainedModelArn", "membershipIdentifier"], "Deletes the model artifacts stored by the service."),
    "DeleteTrainingDataset" => Requires(&["trainingDatasetArn"], "Specifies a training dataset that you want to delete. You can't delete a training dataset if there are any audience models that depend on the training dataset. In Clean Rooms ML, the TrainingDataset is metadata that points to a…"),
    "GetAudienceGenerationJob" => Requires(&["audienceGenerationJobArn"], "Returns information about an audience generation job."),
    "GetAudienceModel" => Requires(&["audienceModelArn"], "Returns information about an audience model"),
    "GetCollaborationConfiguredModelAlgorithmAssociation" => Requires(&["configuredModelAlgorithmAssociationArn", "collaborationIdentifier"], "Returns information about the configured model algorithm association in a collaboration."),
    "GetCollaborationMLInputChannel" => Requires(&["mlInputChannelArn", "collaborationIdentifier"], "Returns information about a specific ML input channel in a collaboration."),
    "GetCollaborationTrainedModel" => Requires(&["trainedModelArn", "collaborationIdentifier"], "Returns information about a trained model in a collaboration."),
    "GetConfiguredAudienceModel" => Requires(&["configuredAudienceModelArn"], "Returns information about a specified configured audience model."),
    "GetConfiguredAudienceModelPolicy" => Requires(&["configuredAudienceModelArn"], "Returns information about a configured audience model policy."),
    "GetConfiguredModelAlgorithm" => Requires(&["configuredModelAlgorithmArn"], "Returns information about a configured model algorithm."),
    "GetConfiguredModelAlgorithmAssociation" => Requires(&["configuredModelAlgorithmAssociationArn", "membershipIdentifier"], "Returns information about a configured model algorithm association."),
    "GetMLConfiguration" => Requires(&["membershipIdentifier"], "Returns information about a specific ML configuration."),
    "GetMLInputChannel" => Requires(&["mlInputChannelArn", "membershipIdentifier"], "Returns information about an ML input channel."),
    "GetTrainedModel" => Requires(&["trainedModelArn", "membershipIdentifier"], "Returns information about a trained model."),
    "GetTrainedModelInferenceJob" => Requires(&["membershipIdentifier", "trainedModelInferenceJobArn"], "Returns information about a trained model inference job."),
    "GetTrainingDataset" => Requires(&["trainingDatasetArn"], "Returns information about a training dataset."),
    "ListAudienceExportJobs" => Output("audienceExportJobs", "Returns a list of the audience export jobs."),
    "ListCollaborationConfiguredModelAlgorithmAssociations" => Requires(&["collaborationIdentifier"], "Returns a list of the configured model algorithm associations in a collaboration."),
    "ListCollaborationMLInputChannels" => Requires(&["collaborationIdentifier"], "Returns a list of the ML input channels in a collaboration."),
    "ListCollaborationTrainedModelExportJobs" => Requires(&["collaborationIdentifier", "trainedModelArn"], "Returns a list of the export jobs for a trained model in a collaboration."),
    "ListCollaborationTrainedModelInferenceJobs" => Requires(&["collaborationIdentifier"], "Returns a list of trained model inference jobs in a specified collaboration."),
    "ListCollaborationTrainedModels" => Requires(&["collaborationIdentifier"], "Returns a list of the trained models in a collaboration."),
    "ListTagsForResource" => Requires(&["resourceArn"], "Returns a list of tags for a provided resource."),
    "ListTrainedModelInferenceJobs" => Requires(&["membershipIdentifier"], "Returns a list of trained model inference jobs that match the request parameters."),
    "ListTrainedModelVersions" => Requires(&["membershipIdentifier", "trainedModelArn"], "Returns a list of trained model versions for a specified trained model. This operation allows you to view all versions of a trained model, including information about their status and creation details. You can use this to track…"),
    "PutConfiguredAudienceModelPolicy" => Requires(&["configuredAudienceModelArn", "configuredAudienceModelPolicy"], "Create or update the resource policy for a configured audience model."),
    "PutMLConfiguration" => Requires(&["membershipIdentifier", "defaultOutputLocation"], "Assigns information about an ML configuration."),
    "StartAudienceExportJob" => Requires(&["name", "audienceGenerationJobArn", "audienceSize"], "Export an audience of a specified size after you have generated an audience."),
    "StartAudienceGenerationJob" => Requires(&["name", "configuredAudienceModelArn", "seedAudience"], "Information necessary to start the audience generation job."),
    "StartTrainedModelExportJob" => Requires(&["name", "trainedModelArn", "membershipIdentifier", "outputConfiguration"], "Provides the information necessary to start a trained model export job."),
    "StartTrainedModelInferenceJob" => Requires(&["membershipIdentifier", "name", "trainedModelArn", "resourceConfig", "outputConfiguration", "dataSource"], "Defines the information necessary to begin a trained model inference job."),
    "TagResource" => Requires(&["resourceArn", "tags"], "Adds metadata tags to a specified resource."),
    "UntagResource" => Requires(&["resourceArn", "tagKeys"], "Removes metadata tags from a specified resource."),
    "UpdateConfiguredAudienceModel" => Requires(&["configuredAudienceModelArn"], "Provides the information necessary to update a configured audience model. Updates that impact audience generation jobs take effect when a new job starts, but do not impact currently running jobs."),
}
