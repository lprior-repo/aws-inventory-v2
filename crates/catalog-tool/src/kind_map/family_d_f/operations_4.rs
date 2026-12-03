use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "elastic-beanstalk" => {
        "DescribeApplicationVersions" => "AWS::ElasticBeanstalk::ApplicationVersion",
        "DescribeEnvironments" => "AWS::ElasticBeanstalk::Environment",
    },
    "elastic-load-balancing" => {
        "DescribeLoadBalancers" => "AWS::ElasticLoadBalancing::LoadBalancer",
    },
    "elasticache" => {
        "DescribeCacheClusters" => "AWS::ElastiCache::CacheCluster",
        "DescribeCacheParameterGroups" => "AWS::ElastiCache::ParameterGroup",
        "DescribeCacheSecurityGroups" => "AWS::ElastiCache::SecurityGroup",
        "DescribeCacheSubnetGroups" => "AWS::ElastiCache::SubnetGroup",
        "DescribeGlobalReplicationGroups" => "AWS::ElastiCache::GlobalReplicationGroup",
        "DescribeReplicationGroups" => "AWS::ElastiCache::ReplicationGroup",
        "DescribeServerlessCaches" => "AWS::ElastiCache::ServerlessCache",
        "DescribeServerlessCacheSnapshots" => "AWS::ApiOnly::ElastiCacheServerlessCacheSnapshot",
        "DescribeSnapshots" => "AWS::ApiOnly::ElastiCacheSnapshot",
        "DescribeUserGroups" => "AWS::ElastiCache::UserGroup",
        "DescribeUsers" => "AWS::ElastiCache::User",
    },
    "elasticsearch-service" => {
        "ListDomainNames" => "AWS::Elasticsearch::Domain",
        "ListVpcEndpoints" => "AWS::ApiOnly::ElasticsearchVpcEndpoint",
        "DescribeInboundCrossClusterSearchConnections" => "AWS::ApiOnly::ElasticsearchInboundCrossClusterConnection",
        "DescribeOutboundCrossClusterSearchConnections" => "AWS::ApiOnly::ElasticsearchOutboundCrossClusterConnection",
        "DescribePackages" => "AWS::ApiOnly::ElasticsearchPackage",
    },
    "elementalinference" => {
        "ListDictionaries" => "AWS::ApiOnly::ElementalInferenceDictionary",
    },
];
