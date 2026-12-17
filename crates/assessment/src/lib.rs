#![forbid(unsafe_code)]

pub mod iac {
    pub mod cdk_assembly;
    pub mod cloudformation_resources;
}
pub mod ops {
    pub mod calendar;
    pub mod calendar_order;
    pub mod certificate_expiry;
    pub mod eks_lifecycle;
    pub mod health_change;
    pub mod instant;
    pub mod lambda_lifecycle;
    pub mod maintenance_calendar;
    pub mod rds_lifecycle;
    pub mod quota_value;
    pub mod service_retirement;
}
pub mod release {
    pub mod z01;
}
pub mod report {
    pub mod template;
}
pub mod snapshot;
