#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/cloud/m01/decision.rs"]
mod production_cloud_provider;

mod production_cloud {
    pub use super::production_cloud_provider::{CloudProvider, ResourceCategory};

    pub mod m04 {
        pub mod production_decision {
            include!("../../crates/assessment/src/cloud/m04/decision.rs");
        }
    }
}

#[cfg(inventory_verus)]
mod verus_bridge {
    use super::production_cloud::m04::production_decision;
    use super::production_cloud::{CloudProvider, ResourceCategory};
    use vstd::prelude::*;

    verus! {
        pub open spec fn production_native_fields_absent(fields_present: bool) -> bool {
            production_decision::native_fields_absent_spec(fields_present)
        }

        pub open spec fn production_admission(scope_complete: bool, tags_complete: bool, native_fields_absent: bool) -> bool {
            production_decision::grouping_admitted_spec(scope_complete, tags_complete, native_fields_absent)
        }

        pub open spec fn production_accepted_facets(scope_complete: bool, tags_complete: bool, native_fields_absent: bool, application_key_exact: bool, provider_kind_supported: bool) -> bool {
            production_decision::grouping_admitted_spec(scope_complete, tags_complete, native_fields_absent)
                && application_key_exact && provider_kind_supported
        }

        pub open spec fn production_key_match(configured: Seq<char>, observed: Seq<char>) -> bool {
            production_decision::application_tag_matches_spec(configured, observed)
        }

        pub open spec fn production_kind_supported(provider: CloudProvider, kind: Seq<char>) -> bool {
            production_decision::category_code_spec(provider, kind) != 0
        }

        proof fn publication_requires_coverage_exact_key_and_supported_provider_kind() {
            assert(production_accepted_facets(true, true, true, true, true));
            assert(!production_accepted_facets(false, true, true, true, true));
            assert(!production_accepted_facets(true, false, true, true, true));
            assert(!production_accepted_facets(true, true, false, true, true));
            assert(!production_accepted_facets(true, true, true, false, true));
            assert(!production_accepted_facets(true, true, true, true, false));
        }

        proof fn grouping_requires_complete_scope_tags_and_no_native_fields() {
            assert(production_native_fields_absent(false));
            assert(!production_native_fields_absent(true));
            assert(production_admission(true, true, production_native_fields_absent(false)));
            assert(!production_admission(true, true, production_native_fields_absent(true)));
            assert(!production_admission(false, true, true));
            assert(!production_admission(true, false, true));
            assert(!production_admission(true, true, false));
            assert(!production_admission(false, false, false));
        }

        proof fn public_grouping_predicate_accepts_only_full_evidence() {
            assert(production_accepted_facets(true, true, true, true, true));
            assert(!production_accepted_facets(false, true, true, true, true));
            assert(!production_accepted_facets(true, false, true, true, true));
            assert(!production_accepted_facets(true, true, false, true, true));
            assert(!production_accepted_facets(true, true, true, false, true));
            assert(!production_accepted_facets(true, true, true, true, false));
        }

        proof fn application_keys_are_case_sensitive() {
            assert(production_key_match("Application"@, "Application"@));
            assert(!production_key_match("Application"@, "application"@));
            assert(!production_key_match("application"@, "Application"@));
        }

        proof fn supported_resource_kinds_match_provider_namespaces() {
            assert(production_decision::category_code_spec(CloudProvider::Aws, "AWS::EC2::Instance"@) == 1);
            assert(production_decision::category_code_spec(CloudProvider::Aws, "AWS::EC2::VPC"@) == 2);
            assert(production_decision::category_code_spec(CloudProvider::Aws, "AWS::S3::Bucket"@) == 3);
            assert(production_decision::category_code_spec(CloudProvider::Azure, "ec2:instance"@) == 0);
            assert(production_decision::category_code_spec(CloudProvider::Azure, "Microsoft.Compute/virtualMachines"@) == 1);
            assert(production_decision::category_code_spec(CloudProvider::Azure, "Microsoft.Network/virtualNetworks"@) == 2);
            assert(production_decision::category_code_spec(CloudProvider::Azure, "Microsoft.Storage/storageAccounts"@) == 3);
            assert(production_decision::category_code_spec(CloudProvider::Gcp, "Microsoft.Compute/virtualMachines"@) == 0);
            assert(production_decision::category_code_spec(CloudProvider::Gcp, "compute.googleapis.com/Instance"@) == 1);
            assert(production_decision::category_code_spec(CloudProvider::Gcp, "compute.googleapis.com/Network"@) == 2);
            assert(production_decision::category_code_spec(CloudProvider::Gcp, "storage.googleapis.com/Bucket"@) == 3);
            assert(production_decision::category_code_spec(CloudProvider::Aws, "compute.googleapis.com/Instance"@) == 0);
            assert(production_decision::category_code_spec(CloudProvider::Aws, "AWS::EC2::instance"@) == 0);
            assert(production_decision::category_code_spec(CloudProvider::Azure, "Microsoft.Network/networkInterfaces"@) == 0);
            assert(production_decision::category_code_spec(CloudProvider::Gcp, "compute.googleapis.com/Disk"@) == 0);
        }
    }
}

fn main() {}
