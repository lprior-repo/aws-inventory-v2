use super::super::construction::Decisions;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeEndpoint",
            "Required selectors EndpointName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members EndpointName, EndpointArn, EndpointConfigName, ProductionVariants, DataCaptureConfig, EndpointStatus, FailureReason, CreationTime, LastModifiedTime, LastDeploymentConfig, AsyncInferenceConfig, PendingDeploymentSummary, ExplainerConfig, ShadowProductionVariants, MetricsConfig. Pinned purpose: Returns the description of an endpoint.",
        ),
        (
            "DescribeEndpointConfig",
            "Required selectors EndpointConfigName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members EndpointConfigName, EndpointConfigArn, ProductionVariants, DataCaptureConfig, KmsKeyId, CreationTime, AsyncInferenceConfig, ExplainerConfig, ShadowProductionVariants, ExecutionRoleArn, VpcConfig, EnableNetworkIsolation, MetricsConfig. Pinned purpose: Returns the description of an endpoint configuration created using the CreateEndpointConfig API.",
        ),
    ],
    denied: &[],
};
