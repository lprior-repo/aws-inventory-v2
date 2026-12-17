#![forbid(unsafe_code)]

pub mod finance {
    pub mod cur_line;
}
pub mod iac {
    pub mod cdk_assembly;
    pub mod cloudformation_resources;
}
pub mod ops {
    pub mod calendar;
    pub mod eks_lifecycle;
    pub mod lambda_lifecycle;
    pub mod quota_value;
    pub mod service_retirement;
}
pub mod prices {
    pub mod p01;
}
pub mod release {
    pub mod z01;
}
pub mod report {
    pub mod template;
}
pub mod snapshot;
