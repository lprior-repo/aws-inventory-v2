use crate::kind_map::MappingSource;
use crate::kind_map::source::operation;

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    operations: &[
        operation(
            "medical-imaging",
            "GetDatastore",
            "AWS::HealthImaging::Datastore",
        ),
        operation(
            "license-manager",
            "GetLicenseConfiguration",
            "AWS::LicenseManager::LicenseConfiguration",
        ),
        operation(
            "lakeformation",
            "DescribeResource",
            "AWS::LakeFormation::Resource",
        ),
        operation(
            "license-manager",
            "GetLicense",
            "AWS::LicenseManager::License",
        ),
        operation(
            "license-manager",
            "GetLicenseAssetGroup",
            "AWS::LicenseManager::LicenseAssetGroup",
        ),
        operation(
            "license-manager",
            "GetLicenseManagerReportGenerator",
            "AWS::LicenseManager::ReportGenerator",
        ),
        operation("lightsail", "GetDisk", "AWS::Lightsail::Disk"),
        operation(
            "lightsail",
            "GetDiskSnapshot",
            "AWS::Lightsail::DiskSnapshot",
        ),
        operation("lightsail", "GetDomain", "AWS::Lightsail::Domain"),
        operation("lightsail", "GetInstance", "AWS::Lightsail::Instance"),
        operation(
            "lightsail",
            "GetInstanceSnapshot",
            "AWS::Lightsail::InstanceSnapshot",
        ),
        operation(
            "lightsail",
            "GetLoadBalancer",
            "AWS::Lightsail::LoadBalancer",
        ),
        operation(
            "lightsail",
            "GetRelationalDatabaseSnapshot",
            "AWS::Lightsail::DatabaseSnapshot",
        ),
        operation("lightsail", "GetStaticIp", "AWS::Lightsail::StaticIp"),
        operation("mediaconvert", "GetQueue", "AWS::MediaConvert::Queue"),
        operation(
            "mediastore",
            "DescribeContainer",
            "AWS::MediaStore::Container",
        ),
        operation(
            "notificationscontacts",
            "GetEmailContact",
            "AWS::NotificationsContacts::EmailContact",
        ),
        operation("outposts", "GetOutpost", "AWS::Outposts::Outpost"),
        operation("outposts", "GetSite", "AWS::Outposts::Site"),
        operation(
            "payment-cryptography",
            "GetAlias",
            "AWS::PaymentCryptography::Alias",
        ),
        operation(
            "pinpoint-email",
            "GetConfigurationSet",
            "AWS::PinpointEmail::ConfigurationSet",
        ),
        operation("pinpoint", "GetApp", "AWS::Pinpoint::App"),
        operation(
            "pinpoint",
            "GetRecommenderConfiguration",
            "AWS::ApiOnly::PinpointRecommenderConfiguration",
        ),
    ],
    ..super::super::EMPTY
};
