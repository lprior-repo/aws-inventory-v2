#![allow(warnings, clippy::all)]

#[path = "cloudformation_required_parent.rs"]
mod cloudformation_required_parent;
#[path = "cloudwatch_alarms.rs"]
mod cloudwatch_alarms;
#[path = "comprehend_required_parent.rs"]
mod comprehend_required_parent;
#[path = "eks_cluster_identity.rs"]
mod eks_cluster_identity;
#[path = "kinesis_video_required_parent.rs"]
mod kinesis_video_required_parent;
#[path = "overlay_behavior.rs"]
mod overlay_behavior;
#[path = "overlay_check.rs"]
mod overlay_check;
#[path = "overlay_check_pagination.rs"]
mod overlay_check_pagination;
#[path = "overlay_deferred_reason.rs"]
mod overlay_deferred_reason;
#[path = "overlay_generated_parity.rs"]
mod overlay_generated_parity;
#[path = "overlay_generated_source.rs"]
mod overlay_generated_source;
#[path = "overlay_generation_cli.rs"]
mod overlay_generation_cli;
#[path = "overlay_generation_safety.rs"]
mod overlay_generation_safety;
#[path = "overlay_properties.rs"]
mod overlay_properties;
#[path = "redshift_required_parent.rs"]
mod redshift_required_parent;
#[path = "s3tables_list_migrations.rs"]
mod s3tables_list_migrations;
