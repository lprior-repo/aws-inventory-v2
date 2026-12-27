use super::lowering::{arn, cursor, from_binding, operations, plan};
use super::{empty, path};
use crate::overlay::{
    Identity, IdentityField, ItemSelector, OperationOverlay, OverlayClass, Paginator,
    ResourceEmission, Scope,
};

super::lowering::reviewed_service! {
    "lambda", "2026-11-15", "Automated Sol model review; no human approval";
    plans operations! {
        "ListCapacityProviders" => plan!(
            Enumerate Region "CapacityProviders", arn("CapacityProviderArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(50)),
        "GetCapacityProvider" => plan!(
            Expand Region "CapacityProvider", arn("CapacityProviderArn")?, Paginator::None,
            bind: from_binding("CapacityProviderName", "ListCapacityProviders", "CapacityProviderArn")?),
        "ListFunctionVersionsByCapacityProvider" => plan!(
            Expand Region "FunctionVersions", arn("FunctionArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(50),
            bind: from_binding("CapacityProviderName", "ListCapacityProviders", "CapacityProviderArn")?),
        "ListCodeSigningConfigs" => plan!(
            Enumerate Region "CodeSigningConfigs", arn("CodeSigningConfigArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(50)),
        "GetCodeSigningConfig" => plan!(
            Expand Region "CodeSigningConfig", arn("CodeSigningConfigArn")?, Paginator::None,
            bind: from_binding("CodeSigningConfigArn", "ListCodeSigningConfigs", "CodeSigningConfigArn")?),
        "ListEventSourceMappings" => plan!(
            Enumerate Region "EventSourceMappings", arn("EventSourceMappingArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(50)),
        "GetEventSourceMapping" => plan!(Expand Region "$", arn("EventSourceMappingArn")?, Paginator::None,
            bind: from_binding("UUID", "ListEventSourceMappings", "UUID")?),
        "ListLayers" => plan!(Enumerate Region "Layers", arn("LayerArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(50)),
        "ListLayerVersions" => plan!(
            Expand Region "LayerVersions", arn("LayerVersionArn")?, cursor("Marker", "NextMarker")?,
            page_size: Some(50),
            bind: from_binding("LayerName", "ListLayers", "LayerArn")?),
        "GetFunctionConfiguration" => plan!(Expand Region "$", arn("FunctionArn")?, Paginator::None,
            exclude_response_members: vec![path("Environment")?, path("ImageConfigResponse")?],
            bind: from_binding("FunctionName", "ListFunctions", "FunctionName")?),
        "ListFunctions" => plan!(
            Enumerate Region "Functions", arn("FunctionArn")?, cursor("Marker", "NextMarker")?,
            additional_resources: vec![ResourceEmission::new("function_versions", ItemSelector::parse("Functions")?, arn("FunctionArn")?)],
            exclude_response_members: vec![path("Functions.Environment")?, path("Functions.ImageConfigResponse")?],
            page_size: Some(50)),
        "ListVersionsByFunction" => plan!(
            Enumerate Region "Versions", arn("FunctionArn")?, cursor("Marker", "NextMarker")?,
            exclude_response_members: vec![
                path("Versions.Environment.Variables")?,
                path("Versions.Environment.Error")?,
                path("Versions.ImageConfigResponse.Error")?,
                path("Versions.RuntimeVersionConfig.Error")?,
            ],
            bind: from_binding("FunctionName", "ListFunctions", "FunctionName")?,
            page_size: Some(50)),
        "ListAliases" => plan!(Expand Region "Aliases", arn("AliasArn")?, cursor("Marker", "NextMarker")?,
            bind: from_binding("FunctionName", "ListFunctions", "FunctionName")?,
            page_size: Some(50)),
        "ListFunctionEventInvokeConfigs" => plan!(
            Expand Region "FunctionEventInvokeConfigs", arn("FunctionArn")?, cursor("Marker", "NextMarker")?,
            bind: from_binding("FunctionName", "ListFunctions", "FunctionName")?,
            page_size: Some(50)),
        "ListFunctionUrlConfigs" => plan!(Expand Region "FunctionUrlConfigs", Identity::CorrelatedKey(vec![
            IdentityField::Request(path("FunctionName")?),
            IdentityField::Selected(path("FunctionArn")?),
        ]), cursor("Marker", "NextMarker")?,
            bind: from_binding("FunctionName", "ListFunctions", "FunctionName")?,
            page_size: Some(50)),
        "ListFunctionsByCodeSigningConfig" => OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        identity: Some(arn("$")?),
        bind: from_binding("CodeSigningConfigArn", "ListCodeSigningConfigs", "CodeSigningConfigArn")?,
        ..empty()
    },
        "ListProvisionedConcurrencyConfigs" => plan!(
            Expand Region "ProvisionedConcurrencyConfigs", arn("FunctionArn")?, cursor("Marker", "NextMarker")?,
            bind: from_binding("FunctionName", "ListFunctions", "FunctionName")?,
            page_size: Some(50)),
    }?;
    deny {
        Content => [
            GetDurableExecution, GetDurableExecutionHistory, GetDurableExecutionState, GetFunction,
            GetLayerVersion, GetLayerVersionByArn,
        ],
        Mutating => [
            AddLayerVersionPermission, AddPermission, CheckpointDurableExecution, CreateAlias,
            CreateCapacityProvider, CreateCodeSigningConfig, CreateEventSourceMapping,
            CreateFunction, CreateFunctionUrlConfig, DeleteAlias, DeleteCapacityProvider,
            DeleteCodeSigningConfig, DeleteEventSourceMapping, DeleteFunction,
            DeleteFunctionCodeSigningConfig, DeleteFunctionConcurrency,
            DeleteFunctionEventInvokeConfig, DeleteFunctionUrlConfig, DeleteLayerVersion,
            DeleteProvisionedConcurrencyConfig, DeleteResourcePolicy, Invoke, InvokeAsync,
            InvokeWithResponseStream, PublishLayerVersion, PublishVersion,
            PutFunctionCodeSigningConfig, PutFunctionConcurrency, PutFunctionEventInvokeConfig,
            PutFunctionRecursionConfig, PutFunctionScalingConfig, PutProvisionedConcurrencyConfig,
            PutResourcePolicy, PutRuntimeManagementConfig, RemoveLayerVersionPermission,
            RemovePermission, SendDurableExecutionCallbackFailure,
            SendDurableExecutionCallbackHeartbeat, SendDurableExecutionCallbackSuccess,
            StopDurableExecution, TagResource, UntagResource, UpdateAlias, UpdateCapacityProvider,
            UpdateCodeSigningConfig, UpdateEventSourceMapping, UpdateFunctionCode,
            UpdateFunctionConfiguration, UpdateFunctionEventInvokeConfig, UpdateFunctionUrlConfig,
        ],
        ReferenceData => [
            GetAccountSettings,
        ],
    }
    defer {
        "GetAlias" => "GetAlias requires correlated FunctionName and Name; ListAliases items contain Name/AliasArn but not the unqualified parent FunctionName. Need a safe complete function discovery source and ancestor-bound input correlation; do not cross-join alias names between functions. Output root AliasArn is otherwise a valid identity; no pagination.",
        "GetFunctionCodeSigningConfig" => "Sanitized ListFunctions now supplies complete FunctionName discovery. This output identifies the function by FunctionName while the canonical function identity is FunctionArn; CodeSigningConfigArn belongs to a different shared resource. Requires parent-identity enrichment rather than publishing a duplicate function or misidentifying the signing configuration.",
        "GetFunctionConcurrency" => "Sanitized ListFunctions supplies FunctionName, but output contains only ReservedConcurrentExecutions. Requires canonical function identity inherited from the bound input and parent enrichment; current identity paths address response members. No pagination.",
        "GetFunctionEventInvokeConfig" => "Sanitized ListFunctions supplies FunctionName and root FunctionArn is usable, but complete version/alias Qualifier coverage requires correlated discovery and a reviewed qualified-configuration kind. ListFunctionEventInvokeConfigs is the paginated per-function alternative; do not collapse qualified configurations onto the unqualified function identity.",
        "GetFunctionRecursionConfig" => "Sanitized ListFunctions supplies unqualified FunctionName, but RecursiveLoop is the only output member and cannot identify a function. Requires canonical parent-input identity and configuration enrichment rather than a second function resource.",
        "GetFunctionScalingConfig" => "Requires correlated unqualified FunctionName plus required published Qualifier. ListVersionsByFunction now safely discovers qualified function versions, but capacity-provider member FunctionArn is qualified and cannot be split by the current binding schema; output FunctionArn is usable after typed ARN/qualifier extraction.",
        "GetFunctionUrlConfig" => "Sanitized ListFunctions and ListAliases discover function and alias metadata, but complete Qualifier correlation and a reviewed URL-configuration kind are required to preserve qualified configurations without overwriting function records. FunctionUrl is configuration only; inventory must never invoke it.",
        "GetLayerVersionPolicy" => "Requires LayerName and VersionNumber correlated across ListLayers parent and ListLayerVersions child; child carries LayerVersionArn/Version, not unversioned LayerName. Need ancestor input binding or typed ARN extraction, integer Version binding, and input-inherited attachment identity because output contains only Policy/RevisionId. Policy is resource configuration, not executable code.",
        "GetPolicy" => "Resource-based IAM policy is configuration, but requires safe complete FunctionName/Qualifier discovery and input-inherited attachment identity; Policy/RevisionId output contains no function identity. Current response-only identity cannot encode this attachment; do not use policy text or revision as identity.",
        "GetProvisionedConcurrencyConfig" => "Requires correlated FunctionName and required alias/version Qualifier plus input-inherited identity: output has concurrency/status fields only. Need safe function/version/alias discovery and attachment identity; ListProvisionedConcurrencyConfigs is the per-function paginated alternative.",
        "GetResourcePolicy" => "Resource policy is configuration, but output Policy/RevisionId has no ResourceArn. Need identity inherited from the required ResourceArn input and complete typed discovery of supported functions/versions/aliases; current response-only identity and one-source binding cannot express the resource union.",
        "GetRuntimeManagementConfig" => "Output root FunctionArn identifies the configuration owner; safe complete FunctionName and correlated optional version/alias Qualifier discovery is missing because FunctionConfiguration listings expose Environment.Variables. RuntimeVersionArn identifies a different object, not the function.",
        "ListDurableExecutionsByFunction" => "Sanitized ListFunctions supplies FunctionName. DurableExecutions contains execution metadata, not function resources; enabling it additionally requires a reviewed execution kind and lifecycle/scope semantics. Never invoke functions to generate executions or enable the separate payload/history/state APIs.",
        "ListTags" => "Requires Resource ARN and returns only a Tags map; no response identity and no paginator. Need input-inherited attachment identity, tag merge semantics, and union fan-out across function/event-source-mapping/code-signing-config/capacity-provider/network-connector resource types accepted by TaggableResource. Current single-source binding cannot express the complete resource union.",
    }
}
