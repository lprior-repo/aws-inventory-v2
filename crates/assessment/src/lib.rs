#![forbid(unsafe_code)]

pub mod iac {
    pub mod cdk_assembly;
    pub mod cdk_declarations;
    pub mod cloudformation_resources;
    mod evidence_json;
}
pub mod ops {
    pub mod quota_value;
}
pub mod release {
    pub mod z01;
}
pub mod report {
    pub mod template;
}
pub mod snapshot;
