use crate::kind_map::MappingSource;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    operations: operation_rows![
        "medical-imaging" => {
            "GetDatastore" => "AWS::HealthImaging::Datastore",
        },
        "license-manager" => {
            "GetLicenseConfiguration" => "AWS::LicenseManager::LicenseConfiguration",
        },
        "lakeformation" => {
            "DescribeResource" => "AWS::LakeFormation::Resource",
        },
        "license-manager" => {
            "GetLicense" => "AWS::LicenseManager::License",
            "GetLicenseAssetGroup" => "AWS::LicenseManager::LicenseAssetGroup",
            "GetLicenseManagerReportGenerator" => "AWS::LicenseManager::ReportGenerator",
        },
        "lightsail" => {
            "GetDisk" => "AWS::Lightsail::Disk",
            "GetDiskSnapshot" => "AWS::Lightsail::DiskSnapshot",
            "GetDomain" => "AWS::Lightsail::Domain",
            "GetInstance" => "AWS::Lightsail::Instance",
            "GetInstanceSnapshot" => "AWS::Lightsail::InstanceSnapshot",
            "GetLoadBalancer" => "AWS::Lightsail::LoadBalancer",
            "GetRelationalDatabaseSnapshot" => "AWS::Lightsail::DatabaseSnapshot",
            "GetStaticIp" => "AWS::Lightsail::StaticIp",
        },
        "mediaconvert" => {
            "GetQueue" => "AWS::MediaConvert::Queue",
        },
        "mediastore" => {
            "DescribeContainer" => "AWS::MediaStore::Container",
        },
        "notificationscontacts" => {
            "GetEmailContact" => "AWS::NotificationsContacts::EmailContact",
        },
        "outposts" => {
            "GetOutpost" => "AWS::Outposts::Outpost",
            "GetSite" => "AWS::Outposts::Site",
        },
        "payment-cryptography" => {
            "GetAlias" => "AWS::PaymentCryptography::Alias",
        },
        "pinpoint-email" => {
            "GetConfigurationSet" => "AWS::PinpointEmail::ConfigurationSet",
        },
        "pinpoint" => {
            "GetApp" => "AWS::Pinpoint::App",
            "GetRecommenderConfiguration" => "AWS::ApiOnly::PinpointRecommenderConfiguration",
        },
    ],
    ..super::super::EMPTY
};
