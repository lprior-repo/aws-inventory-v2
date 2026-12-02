use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "amplifybackend" => {
        "ListS3Buckets" => "AWS::S3::Bucket",
    },
    "api-gateway" => {
        "GetAccount" => "AWS::ApiGateway::Account",
        "GetApiKeys" => "AWS::ApiGateway::ApiKey",
        "GetClientCertificates" => "AWS::ApiGateway::ClientCertificate",
        "GetDomainName" => "AWS::ApiGateway::DomainName",
        "GetDomainNameAccessAssociations" => "AWS::ApiGateway::DomainNameAccessAssociation",
        "GetDomainNames" => "AWS::ApiGateway::DomainName",
        "GetRestApi" => "AWS::ApiGateway::RestApi",
        "GetRestApis" => "AWS::ApiGateway::RestApi",
        "GetUsagePlan" => "AWS::ApiGateway::UsagePlan",
        "GetUsagePlans" => "AWS::ApiGateway::UsagePlan",
        "GetVpcLink" => "AWS::ApiGateway::VpcLink",
        "GetVpcLinks" => "AWS::ApiGateway::VpcLink",
    },
    "apigatewayv2" => {
        "GetApi" => "AWS::ApiGatewayV2::Api",
        "GetApis" => "AWS::ApiGatewayV2::Api",
        "GetDomainName" => "AWS::ApiGatewayV2::DomainName",
        "GetDomainNames" => "AWS::ApiGatewayV2::DomainName",
        "GetVpcLink" => "AWS::ApiGatewayV2::VpcLink",
        "GetVpcLinks" => "AWS::ApiGatewayV2::VpcLink",
        "ListPortalProducts" => "AWS::ApiOnly::ApiGatewayV2PortalProduct",
    },
];
