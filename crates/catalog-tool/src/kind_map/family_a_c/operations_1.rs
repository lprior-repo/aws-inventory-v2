use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("amplifybackend", "ListS3Buckets", "AWS::S3::Bucket"),
    operation("api-gateway", "GetAccount", "AWS::ApiGateway::Account"),
    operation("api-gateway", "GetApiKeys", "AWS::ApiGateway::ApiKey"),
    operation(
        "api-gateway",
        "GetClientCertificates",
        "AWS::ApiGateway::ClientCertificate",
    ),
    operation(
        "api-gateway",
        "GetDomainName",
        "AWS::ApiGateway::DomainName",
    ),
    operation(
        "api-gateway",
        "GetDomainNameAccessAssociations",
        "AWS::ApiGateway::DomainNameAccessAssociation",
    ),
    operation(
        "api-gateway",
        "GetDomainNames",
        "AWS::ApiGateway::DomainName",
    ),
    operation("api-gateway", "GetRestApi", "AWS::ApiGateway::RestApi"),
    operation("api-gateway", "GetRestApis", "AWS::ApiGateway::RestApi"),
    operation("api-gateway", "GetUsagePlan", "AWS::ApiGateway::UsagePlan"),
    operation("api-gateway", "GetUsagePlans", "AWS::ApiGateway::UsagePlan"),
    operation("api-gateway", "GetVpcLink", "AWS::ApiGateway::VpcLink"),
    operation("api-gateway", "GetVpcLinks", "AWS::ApiGateway::VpcLink"),
    operation("apigatewayv2", "GetApi", "AWS::ApiGatewayV2::Api"),
    operation("apigatewayv2", "GetApis", "AWS::ApiGatewayV2::Api"),
    operation(
        "apigatewayv2",
        "GetDomainName",
        "AWS::ApiGatewayV2::DomainName",
    ),
    operation(
        "apigatewayv2",
        "GetDomainNames",
        "AWS::ApiGatewayV2::DomainName",
    ),
    operation("apigatewayv2", "GetVpcLink", "AWS::ApiGatewayV2::VpcLink"),
    operation("apigatewayv2", "GetVpcLinks", "AWS::ApiGatewayV2::VpcLink"),
    operation(
        "apigatewayv2",
        "ListPortalProducts",
        "AWS::ApiOnly::ApiGatewayV2PortalProduct",
    ),
];
