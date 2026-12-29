#![allow(warnings, clippy::all)]

#[path = "../../core/tests/support/runtime_provenance.rs"]
mod runtime_provenance;

#[path = "binding_runtime.rs"]
mod binding_runtime;
#[path = "coverage_denominator.rs"]
mod coverage_denominator;
#[path = "endpoint_policy_runtime.rs"]
mod endpoint_policy_runtime;
#[path = "execution_index.rs"]
mod execution_index;
#[path = "identity_runtime.rs"]
mod identity_runtime;
#[path = "map_exclusion_runtime.rs"]
mod map_exclusion_runtime;
#[path = "member_exclusion_runtime.rs"]
mod member_exclusion_runtime;
#[path = "name_list_arn_identity.rs"]
mod name_list_arn_identity;
#[path = "names_runtime_catalog.rs"]
mod names_runtime_catalog;
#[path = "quota_runtime.rs"]
mod quota_runtime;
#[path = "row_policy_runtime.rs"]
mod row_policy_runtime;
#[path = "scalar_runtime.rs"]
mod scalar_runtime;
#[path = "skip_validation.rs"]
mod skip_validation;
#[path = "tag_runtime.rs"]
mod tag_runtime;
#[path = "token_pair_optional_flag.rs"]
mod token_pair_optional_flag;
#[path = "typed_identity_runtime.rs"]
mod typed_identity_runtime;
#[path = "wire_metadata.rs"]
mod wire_metadata;
