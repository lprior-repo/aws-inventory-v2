#![forbid(unsafe_code)]

pub mod finance {
    pub mod charge_category;
    pub mod cur2_adapter;
    pub mod cur_line;
    pub mod resource_identity;
}
pub mod iac {
    pub mod cdk_assembly;
    pub mod cdk_declarations;
    pub mod cloudformation_resources;
    mod evidence_json;
}
pub mod ops {
    pub mod calendar;
    pub mod eks_lifecycle;
    pub mod lambda_lifecycle;
    pub mod quota_value;
    pub mod service_retirement;
}
pub mod ownership {
    pub mod u01;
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
