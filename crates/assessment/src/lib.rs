#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![cfg_attr(kani, feature(ascii_char))]
#[cfg(test)]
extern crate self as inventory_assessment;

fn try_vec_exact<T, E>(capacity: usize, allocation_error: E) -> Result<Vec<T>, E> {
    let mut values = Vec::new();
    values
        .try_reserve_exact(capacity)
        .map_err(|_| allocation_error)?;
    Ok(values)
}

fn try_vec<T, E>(capacity: usize, allocation_error: E) -> Result<Vec<T>, E> {
    let mut values = Vec::new();
    values.try_reserve(capacity).map_err(|_| allocation_error)?;
    Ok(values)
}

macro_rules! map_failure {
    ($source:ty => $error:ident::$variant:ident) => {
        impl From<$source> for $error {
            fn from(_: $source) -> Self {
                Self::$variant
            }
        }
    };
}

macro_rules! new_from_fields {
    ($vis:vis $($qualifier:ident)? ($($field:ident: $ty:ty),+ $(,)?)) => {
        $vis $($qualifier)? fn new($($field: $ty),+) -> Self {
            Self { $($field),+ }
        }
    };
}

macro_rules! read_fields {
    ($($mode:ident $field:ident: $ty:ty;)+) => {
        $(read_fields!(@$mode $field: $ty);)+
    };
    (@value $field:ident: $ty:ty) => { pub fn $field(&self) -> $ty { self.$field } };
    (@borrow $field:ident: $ty:ty) => { pub fn $field(&self) -> $ty { &self.$field } };
    (@take $field:ident: $ty:ty) => { pub fn $field(self) -> $ty { self.$field } };
    (@const_value $field:ident: $ty:ty) => { pub const fn $field(&self) -> $ty { self.$field } };
    (@const_borrow $field:ident: $ty:ty) => { pub const fn $field(&self) -> $ty { &self.$field } };
    (@const_take $field:ident: $ty:ty) => { pub const fn $field(self) -> $ty { self.$field } };
}

macro_rules! record {
    ($(#[$attr:meta])* pub struct $name:ident $(<$($life:lifetime),+>)? {
        $(@new($($ctor:tt)+);)?
        $($field:ident: $ty:ty $(=> $mode:ident $($out:ty)?)?,)+
    }) => {
        $(#[$attr])*
        pub struct $name $(<$($life),+>)? { $($field: $ty),+ }

        impl $(<$($life),+>)? $name $(<$($life),+>)? {
            record!(@constructor [$($($ctor)+)?] ($($field: $ty),+));
            $($(record!(@read $mode $field: $ty $(=> $out)?);)?)+
        }
    };
    (@constructor [] $fields:tt) => {};
    (@constructor [$($ctor:tt)+] $fields:tt) => { new_from_fields!($($ctor)+ $fields); };
    (@read $mode:ident $field:ident: $ty:ty) => { read_fields!(@$mode $field: $ty); };
    (@read $mode:ident $field:ident: $ty:ty => $out:ty) => { read_fields!(@$mode $field: $out); };
}

pub mod cloud;
pub use cloud::*;
pub mod evidence_types;

pub mod evidence {
    pub mod e01;
    pub mod e02;
    pub mod e03;
    pub mod e04;
    pub mod e05;
    pub mod e06;
    pub mod e07;
    pub mod edge;
    pub mod estate;
    pub mod fact;
    pub mod meter;
    pub mod status;
    pub mod view;
}
pub mod finance {
    pub mod account_allocation;
    pub mod annualized_cost;
    pub mod attribution_coverage;
    pub mod b27;
    pub mod bedrock_spend;
    pub mod bill;
    pub mod charge_category;
    pub mod commitment_charge;
    pub mod commitment_utilization;
    pub mod cost_explorer_adapter;
    pub mod cost_explorer_query;
    pub mod cost_reconciliation;
    pub mod cost_trend;
    pub mod cur2_adapter;
    pub mod cur_attribution;
    pub mod cur_line;
    pub mod discount_allocation;
    pub mod gpu_sagemaker_spend;
    pub mod orphan_cost;
    pub mod owner_allocation;
    pub mod region_allocation;
    pub mod resource_identity;
    pub mod shared_cost;
    pub mod usage_estimate;
}
pub mod waste {
    macro_rules! labels {
        ($name:ident($(&$borrow:ident)? $($owned:ident)?) $($variant:ident => $value:literal),+ $(,)?) => {
            impl $name {
                pub const fn as_str($(&$borrow)? $($owned)?) -> &'static str {
                    match $($borrow)? $($owned)? { $(Self::$variant => $value),+ }
                }
            }
        };
    }

    const EC2_INSTANCE: &str = "AWS::EC2::Instance";

    mod hourly;
    mod live_consumer;
    mod micros;
    mod priced_consumer;
    #[cfg(not(inventory_verus))]
    pub mod registry;
    #[cfg(test)]
    mod test_fixtures;
    pub mod wbackup01;
    pub mod wbackup02;
    pub mod wbackup03;
    pub mod wbackup04;
    pub mod wbackup05;
    pub mod wbackup06;
    pub mod wbalancing01;
    pub mod wbalancing02;
    pub mod wbalancing03;
    pub mod wbalancing04;
    pub mod wbalancing05;
    pub mod wcloudwatch01;
    pub mod wcloudwatch02;
    pub mod wcloudwatch03;
    pub mod wcloudwatch04;
    pub mod wcontainers01;
    pub mod wcontainers02;
    pub mod wcontainers03;
    pub mod wcontainers04;
    pub mod wcontainers05;
    pub mod wcontainers06;
    pub mod wcontainers07;
    pub mod wcontainers08;
    pub mod wdynamodb01;
    pub mod wdynamodb02;
    pub mod wdynamodb03;
    pub mod wdynamodb04;
    pub mod webs01;
    pub mod webs02;
    pub mod webs03;
    pub mod webs04;
    pub mod webs05;
    pub mod webs06;
    pub mod wec201;
    pub mod wec202;
    pub mod wec203;
    pub mod wec204;
    pub mod wec205;
    pub mod wec206;
    pub mod wec207;
    pub mod wec208;
    mod wec_wml_shared;
    pub mod wlambda01;
    pub mod wlambda02;
    pub mod wlambda03;
    pub mod wlambda04;
    pub mod wlambda05;
    pub mod wml01;
    pub mod wml02;
    pub mod wml03;
    pub mod wml04;
    pub mod wml05;
    pub mod wnetwork01;
    pub mod wnetwork02;
    pub mod wnetwork03;
    pub mod wnetwork04;
    pub mod wnetwork05;
    pub mod wnetwork06;
    pub mod wnetwork07;
    pub mod wnetwork08;
    pub mod wother01;
    pub mod wother02;
    pub mod wother03;
    pub mod wother04;
    pub mod wother05;
    pub mod wother06;
    pub mod wother07;
    pub mod wother08;
    pub mod wrds01;
    pub mod wrds02;
    pub mod wrds03;
    pub mod wrds04;
    pub mod wrds05;
    pub mod wrds06;
    pub mod wrds07;
    pub mod wrds08;
    pub mod ws301;
    pub mod ws302;
    pub mod ws303;
    pub mod ws304;
    pub mod ws305;
    pub mod ws306;
    pub mod ws307;
    pub mod ws308;
}
pub mod experience {
    pub mod x05;
}
pub mod history {
    pub mod h01;
    pub mod h03;
    pub mod h04;
    pub mod h05;
}
pub mod iac {
    pub mod adoption;
    pub mod cdk_assembly;
    pub mod cdk_declarations;
    pub mod cdk_ingest;
    pub mod cloudformation_coverage;
    pub mod cloudformation_ingest;
    pub mod cloudformation_matching;
    pub mod cloudformation_resources;
    pub mod cloudformation_stack;
    pub mod config_comparison;
    pub mod declared_config;
    mod evidence_json;
    pub mod git_source;
    pub mod import_suggestions;
    pub mod pulumi_export;
    pub mod pulumi_ingest;
    pub mod pulumi_matching;
    pub mod source_association;
    pub mod terraform_coverage;
    pub mod terraform_state;
}
pub mod maps {
    pub mod account;
    pub mod aggregation;
    pub mod application;
    pub mod budget;
    pub mod compute;
    pub mod data;
    pub mod drawio;
    pub mod financial;
    pub mod global;
    pub mod graph;
    pub mod html;
    pub mod html_path;
    pub mod inherited_ownership;
    pub mod layout;
    pub mod mermaid;
    pub mod organization;
    pub mod ownership;
    pub mod path;
    pub mod path_report;
    pub mod pdf;
    pub mod png;
    pub mod scene;
    pub mod serverless;
    pub mod svg;
    pub mod vpc;

    use crate::snapshot::s05::ResolutionStatus;
    use graph::SnapshotCoverage;

    pub(crate) const fn coverage_label(coverage: SnapshotCoverage) -> &'static str {
        match coverage {
            SnapshotCoverage::Complete => "complete",
            SnapshotCoverage::Partial => "partial",
            SnapshotCoverage::Failed => "failed",
            SnapshotCoverage::Unobserved => "unobserved",
        }
    }

    const fn status_class(status: ResolutionStatus) -> &'static str {
        match status {
            ResolutionStatus::Unresolved => "unresolved",
            ResolutionStatus::UnverifiedClaim => "unverified-claim",
            ResolutionStatus::VerifiedResolved => "verified-resolved",
            ResolutionStatus::VerifiedAmbiguous => "verified-ambiguous",
        }
    }
}
pub mod ops {
    pub mod calendar;
    pub mod capacity_inventory;
    pub mod certificate_expiry;
    pub mod certificate_horizon;
    pub mod deadlines;
    pub mod eks_exposure;
    pub mod eks_extended_cost;
    pub mod eks_lifecycle;
    pub mod health_change;
    pub mod health_coverage;
    pub mod instant;
    pub mod lambda_exposure;
    pub mod lambda_lifecycle;
    pub mod maintenance_calendar;
    pub mod networking_cost;
    pub mod o22;
    pub mod o24;
    pub mod o26;
    pub mod quota_forecast;
    pub mod quota_pressure_report;
    pub mod quota_trend;
    pub mod quota_usage_window;
    pub mod quota_utilization;
    pub mod quota_value;
    pub mod rds_cost;
    pub mod rds_exposure;
    pub mod rds_lifecycle;
    pub mod retirement_impact;
    pub mod service_retirement;
}
pub mod ownership {
    pub mod app;
    pub mod owner;
    pub mod report;
    pub mod u01;
    pub mod u02;
    pub mod u03;
    pub mod u04;
    pub mod u05;
}
pub mod prices {
    pub mod p01;
    pub mod p02;
    pub mod p03;
    pub mod p04;
    pub mod p05;
    pub mod p06;
    pub mod p07;
    pub mod p08;
    pub mod quote;
    pub mod rate;
}
pub mod query {
    pub mod library;
    pub mod q01;
    pub mod q02;
    pub mod q03;
    pub mod q05;
    pub mod q06;
    pub mod q07;
    pub mod q08;
    pub mod q09;
    pub mod q10;
}
pub mod release {
    pub mod z01;
}
pub mod report {
    pub mod action_plan;
    pub mod branding;
    pub mod compose;
    pub mod csv;
    pub mod evidence;
    pub mod finance;
    mod finance_json;
    pub mod delivery {
        pub mod bounds;
        pub mod path;
    }
    pub mod filter;
    pub mod filter_controls;
    pub mod html;
    pub mod json;
    pub mod ownership_coverage;
    pub mod parquet;
    pub mod pdf;
    pub mod redaction;
    pub mod sections;
    pub mod share_manifest;
    pub mod template;

    use crate::evidence::{fact::NextAction, view::SectionStatus};
    use action_plan::ActionUrgency;

    fn action_label(action: NextAction) -> &'static str {
        match action {
            NextAction::Assess => "assess",
            NextAction::Refresh => "refresh",
            NextAction::CollectMissing => "collect missing evidence",
            NextAction::RestoreAccess => "restore access",
            NextAction::ReviewRule => "review rule",
            NextAction::ReviewSuppression => "review suppression",
            NextAction::ReviewEligibility => "review eligibility",
            NextAction::ResolveScope => "resolve scope",
        }
    }

    fn urgency_label(urgency: ActionUrgency) -> &'static str {
        match urgency {
            ActionUrgency::Critical => "critical",
            ActionUrgency::High => "high",
            ActionUrgency::Medium => "medium",
            ActionUrgency::Low => "low",
        }
    }

    fn section_status(status: SectionStatus) -> &'static str {
        match status {
            SectionStatus::Unknown => "unknown",
            SectionStatus::Complete => "complete",
            SectionStatus::Partial => "partial",
            SectionStatus::Unavailable => "unavailable",
        }
    }
}
pub mod snapshot;
