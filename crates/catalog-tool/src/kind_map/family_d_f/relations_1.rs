use crate::kind_map::RelationMapping;
use crate::kind_map::relation_selectors::relation_rows;

pub(super) const ENTRIES: &[RelationMapping<'static>] = relation_rows![
    selected_account_region => "AWS::ApiOnly::ForecastForecast" => "DatasetGroupArn" => "AWS::Forecast::DatasetGroup" => "DatasetGroupArn" => "USES_DATASET_GROUP",
    selected_account_region => "AWS::ApiOnly::ForecastPredictor" => "DatasetGroupArn" => "AWS::Forecast::DatasetGroup" => "DatasetGroupArn" => "USES_DATASET_GROUP",
    selected_account_region => "AWS::ApiOnly::ForecastWhatIfAnalysis" => "ForecastArn" => "AWS::ApiOnly::ForecastForecast" => "ForecastArn" => "ANALYZES_FORECAST",
    selected_account_region => "AWS::ApiOnly::ForecastWhatIfForecast" => "WhatIfAnalysisArn" => "AWS::ApiOnly::ForecastWhatIfAnalysis" => "WhatIfAnalysisArn" => "USES_ANALYSIS",
    request_account_region => "AWS::EKS::AccessEntry" => "clusterName" => "AWS::EKS::Cluster" => "name" => "IN_CLUSTER",
    request_account_region => "AWS::EKS::Addon" => "clusterName" => "AWS::EKS::Cluster" => "name" => "IN_CLUSTER",
    selected_account => "AWS::EKS::Addon" => "serviceAccountRoleArn" => "AWS::IAM::Role" => "Arn" => "ASSUMES_ROLE",
    request_account_region => "AWS::EKS::FargateProfile" => "clusterName" => "AWS::EKS::Cluster" => "name" => "IN_CLUSTER",
    selected_account => "AWS::EKS::FargateProfile" => "podExecutionRoleArn" => "AWS::IAM::Role" => "Arn" => "ASSUMES_ROLE",
    selected_account_region => "AWS::EKS::FargateProfile" => "subnets" => "AWS::EC2::Subnet" => "SubnetId" => "USES_SUBNET",
    request_account_region => "AWS::EKS::IdentityProviderConfig" => "clusterName" => "AWS::EKS::Cluster" => "name" => "IN_CLUSTER",
    request_account_region => "AWS::EKS::Nodegroup" => "clusterName" => "AWS::EKS::Cluster" => "name" => "IN_CLUSTER",
    selected_account => "AWS::EKS::Nodegroup" => "nodeRole" => "AWS::IAM::Role" => "Arn" => "ASSUMES_ROLE",
    selected_account_region => "AWS::EKS::Nodegroup" => "subnets" => "AWS::EC2::Subnet" => "SubnetId" => "USES_SUBNET",
    request_account_region => "AWS::ApiOnly::EKSAssociatedAccessPolicy" => "clusterName" => "AWS::EKS::Cluster" => "name" => "IN_CLUSTER",
    request_account_region => "AWS::ApiOnly::EKSClusterCertificateAuthority" => "clusterName" => "AWS::EKS::Cluster" => "name" => "IN_CLUSTER",
    request_account_region => "AWS::ApiOnly::ELBv2TrustStoreAssociation" => "TrustStoreArn" => "AWS::ElasticLoadBalancingV2::TrustStore" => "TrustStoreArn" => "IN_TRUST_STORE",
];
