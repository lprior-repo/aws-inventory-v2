use crate::kind_map::MappingSource;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    operations: operation_rows![
        "medical-imaging" => { HealthImaging::Datastore => [GetDatastore] },
        "license-manager" => { LicenseManager::LicenseConfiguration => [GetLicenseConfiguration] },
        "lakeformation" => { LakeFormation::Resource => [DescribeResource] },
        "license-manager" => {
            LicenseManager::License => [GetLicense],
            LicenseManager::LicenseAssetGroup => [GetLicenseAssetGroup],
            LicenseManager::ReportGenerator => [GetLicenseManagerReportGenerator],
        },
        "lightsail" => {
            Lightsail::Disk => [GetDisk],
            Lightsail::DiskSnapshot => [GetDiskSnapshot],
            Lightsail::Domain => [GetDomain],
            Lightsail::Instance => [GetInstance],
            Lightsail::InstanceSnapshot => [GetInstanceSnapshot],
            Lightsail::LoadBalancer => [GetLoadBalancer],
            Lightsail::DatabaseSnapshot => [GetRelationalDatabaseSnapshot],
            Lightsail::StaticIp => [GetStaticIp],
        },
        "mediaconvert" => { MediaConvert::Queue => [GetQueue] },
        "mediastore" => { MediaStore::Container => [DescribeContainer] },
        "notificationscontacts" => { NotificationsContacts::EmailContact => [GetEmailContact] },
        "outposts" => {
            Outposts::Outpost => [GetOutpost],
            Outposts::Site => [GetSite],
        },
        "payment-cryptography" => { PaymentCryptography::Alias => [GetAlias] },
        "pinpoint-email" => { PinpointEmail::ConfigurationSet => [GetConfigurationSet] },
        "pinpoint" => {
            Pinpoint::App => [GetApp],
            ApiOnly::PinpointRecommenderConfiguration => [GetRecommenderConfiguration],
        },
    ],
    ..super::super::EMPTY
};
