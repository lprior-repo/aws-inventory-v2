#[cfg(flux)]
use super::super::{CloudProvider, ResourceCategory};
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == native_fields_absent_spec(fields_present),))]
#[cfg_attr(flux, flux::sig(fn(fields_present: bool) -> bool{v: v == !fields_present}))]
pub fn native_fields_absent(fields_present: bool) -> bool {
    !fields_present
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == grouping_admitted_spec(scope_complete, tags_complete, native_fields_absent),
))]
#[cfg_attr(flux, flux::sig(fn(scope_complete: bool, tags_complete: bool, native_fields_absent: bool) -> bool{v: v == (scope_complete && tags_complete && native_fields_absent)}))]
pub fn grouping_admitted(
    scope_complete: bool,
    tags_complete: bool,
    native_fields_absent: bool,
) -> bool {
    scope_complete && tags_complete && native_fields_absent
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == facet_inputs_admitted_spec(scope_complete, tags_complete, native_fields_absent, category_supported, application_present),
))]
#[cfg_attr(flux, flux::sig(fn(scope_complete: bool, tags_complete: bool, native_fields_absent: bool, category_supported: bool, application_present: bool) -> bool{v: v == (scope_complete && tags_complete && native_fields_absent && category_supported && application_present)}))]
pub fn facet_inputs_admitted(
    scope_complete: bool,
    tags_complete: bool,
    native_fields_absent: bool,
    category_supported: bool,
    application_present: bool,
) -> bool {
    grouping_admitted(scope_complete, tags_complete, native_fields_absent)
        && category_supported
        && application_present
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == application_tag_matches_spec(configured@, observed@),
))]
pub fn application_tag_matches(configured: &str, observed: &str) -> bool {
    configured == observed
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resource_category_spec(provider, kind@),
    result.is_some() == (category_code_spec(provider, kind@) != 0),
))]
pub fn resource_category(
    provider: super::super::CloudProvider,
    kind: &str,
) -> Option<super::super::ResourceCategory> {
    let category = category_code(provider, kind);
    category_from_code(category)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == category_from_code_spec(code as int),))]
#[cfg_attr(flux, flux::sig(fn(code: i32{code == 0 || code == 1 || code == 2 || code == 3}) -> Option<ResourceCategory[if code == 1 { 1 } else if code == 2 { 2 } else if code == 3 { 3 } else { 1 }]>[code != 0]))]
fn category_from_code(code: i32) -> Option<super::super::ResourceCategory> {
    match code {
        1 => {
            #[cfg(inventory_verus)]
            proof! {
                assert(category_from_code_spec(code as int) == Some(super::super::ResourceCategory::Compute)) by {
                    reveal(category_from_code_spec);
                }
            }
            Some(super::super::ResourceCategory::Compute)
        }
        2 => {
            #[cfg(inventory_verus)]
            proof! {
                assert(category_from_code_spec(code as int) == Some(super::super::ResourceCategory::Network)) by {
                    reveal(category_from_code_spec);
                }
            }
            Some(super::super::ResourceCategory::Network)
        }
        3 => {
            #[cfg(inventory_verus)]
            proof! {
                assert(category_from_code_spec(code as int) == Some(super::super::ResourceCategory::Storage)) by {
                    reveal(category_from_code_spec);
                }
            }
            Some(super::super::ResourceCategory::Storage)
        }
        _ => {
            #[cfg(inventory_verus)]
            proof! {
                assert(category_from_code_spec(code as int) == None) by {
                    reveal(category_from_code_spec);
                }
            }
            None
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == category_code_spec(provider, kind@),
))]
#[cfg_attr(flux, flux::sig(fn(provider: CloudProvider, kind: &str) -> i32{code: code == 0 || code == 1 || code == 2 || code == 3}))]
fn category_code(provider: super::super::CloudProvider, kind: &str) -> i32 {
    match provider {
        super::super::CloudProvider::Aws => {
            if application_tag_matches(kind, "AWS::EC2::Instance") {
                #[cfg(inventory_verus)]
                proof! {
                    assert(provider == super::super::CloudProvider::Aws);
                    assert(kind@ == "AWS::EC2::Instance"@) by { reveal(application_tag_matches_spec); }
                    assert(application_tag_matches_spec("AWS::EC2::Instance"@, kind@)) by { reveal(application_tag_matches_spec); }
                    exact_category_code(provider, kind, 1);
                }
                1
            } else if application_tag_matches(kind, "AWS::EC2::VPC") {
                #[cfg(inventory_verus)]
                proof! {
                    assert(provider == super::super::CloudProvider::Aws);
                    assert(kind@ != "AWS::EC2::Instance"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ == "AWS::EC2::VPC"@) by { reveal(application_tag_matches_spec); }
                    assert(application_tag_matches_spec("AWS::EC2::VPC"@, kind@)) by { reveal(application_tag_matches_spec); }
                    exact_category_code(provider, kind, 2);
                }
                2
            } else if application_tag_matches(kind, "AWS::S3::Bucket") {
                #[cfg(inventory_verus)]
                proof! {
                    assert(provider == super::super::CloudProvider::Aws);
                    assert(kind@ != "AWS::EC2::Instance"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ != "AWS::EC2::VPC"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ == "AWS::S3::Bucket"@) by { reveal(application_tag_matches_spec); }
                    assert(application_tag_matches_spec("AWS::S3::Bucket"@, kind@)) by { reveal(application_tag_matches_spec); }
                    exact_category_code(provider, kind, 3);
                }
                3
            } else {
                #[cfg(inventory_verus)]
                proof! {
                    assert(provider == super::super::CloudProvider::Aws);
                    assert(kind@ != "AWS::EC2::Instance"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ != "AWS::EC2::VPC"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ != "AWS::S3::Bucket"@) by { reveal(application_tag_matches_spec); }
                    unsupported_category_code(provider, kind);
                }
                0
            }
        }
        super::super::CloudProvider::Azure => {
            if application_tag_matches(kind, "Microsoft.Compute/virtualMachines") {
                #[cfg(inventory_verus)]
                proof! {
                    assert(provider == super::super::CloudProvider::Azure);
                    assert(kind@ == "Microsoft.Compute/virtualMachines"@) by { reveal(application_tag_matches_spec); }
                    assert(application_tag_matches_spec("Microsoft.Compute/virtualMachines"@, kind@)) by { reveal(application_tag_matches_spec); }
                    exact_category_code(provider, kind, 1);
                }
                1
            } else if application_tag_matches(kind, "Microsoft.Network/virtualNetworks") {
                #[cfg(inventory_verus)]
                proof! {
                    assert(provider == super::super::CloudProvider::Azure);
                    assert(kind@ != "Microsoft.Compute/virtualMachines"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ == "Microsoft.Network/virtualNetworks"@) by { reveal(application_tag_matches_spec); }
                    assert(application_tag_matches_spec("Microsoft.Network/virtualNetworks"@, kind@)) by { reveal(application_tag_matches_spec); }
                    exact_category_code(provider, kind, 2);
                }
                2
            } else if application_tag_matches(kind, "Microsoft.Storage/storageAccounts") {
                #[cfg(inventory_verus)]
                proof! {
                    assert(provider == super::super::CloudProvider::Azure);
                    assert(kind@ != "Microsoft.Compute/virtualMachines"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ != "Microsoft.Network/virtualNetworks"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ == "Microsoft.Storage/storageAccounts"@) by { reveal(application_tag_matches_spec); }
                    assert(application_tag_matches_spec("Microsoft.Storage/storageAccounts"@, kind@)) by { reveal(application_tag_matches_spec); }
                    exact_category_code(provider, kind, 3);
                }
                3
            } else {
                #[cfg(inventory_verus)]
                proof! {
                    assert(provider == super::super::CloudProvider::Azure);
                    assert(kind@ != "Microsoft.Compute/virtualMachines"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ != "Microsoft.Network/virtualNetworks"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ != "Microsoft.Storage/storageAccounts"@) by { reveal(application_tag_matches_spec); }
                    unsupported_category_code(provider, kind);
                }
                0
            }
        }
        super::super::CloudProvider::Gcp => {
            if application_tag_matches(kind, "compute.googleapis.com/Instance") {
                #[cfg(inventory_verus)]
                proof! {
                    assert(provider == super::super::CloudProvider::Gcp);
                    assert(kind@ == "compute.googleapis.com/Instance"@) by { reveal(application_tag_matches_spec); }
                    assert(application_tag_matches_spec("compute.googleapis.com/Instance"@, kind@)) by { reveal(application_tag_matches_spec); }
                    exact_category_code(provider, kind, 1);
                }
                1
            } else if application_tag_matches(kind, "compute.googleapis.com/Network") {
                #[cfg(inventory_verus)]
                proof! {
                    assert(provider == super::super::CloudProvider::Gcp);
                    assert(kind@ != "compute.googleapis.com/Instance"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ == "compute.googleapis.com/Network"@) by { reveal(application_tag_matches_spec); }
                    assert(application_tag_matches_spec("compute.googleapis.com/Network"@, kind@)) by { reveal(application_tag_matches_spec); }
                    exact_category_code(provider, kind, 2);
                }
                2
            } else if application_tag_matches(kind, "storage.googleapis.com/Bucket") {
                #[cfg(inventory_verus)]
                proof! {
                    assert(provider == super::super::CloudProvider::Gcp);
                    assert(kind@ != "compute.googleapis.com/Instance"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ != "compute.googleapis.com/Network"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ == "storage.googleapis.com/Bucket"@) by { reveal(application_tag_matches_spec); }
                    assert(application_tag_matches_spec("storage.googleapis.com/Bucket"@, kind@)) by { reveal(application_tag_matches_spec); }
                    exact_category_code(provider, kind, 3);
                }
                3
            } else {
                #[cfg(inventory_verus)]
                proof! {
                    assert(provider == super::super::CloudProvider::Gcp);
                    assert(kind@ != "compute.googleapis.com/Instance"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ != "compute.googleapis.com/Network"@) by { reveal(application_tag_matches_spec); }
                    assert(kind@ != "storage.googleapis.com/Bucket"@) by { reveal(application_tag_matches_spec); }
                    unsupported_category_code(provider, kind);
                }
                0
            }
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn native_fields_absent_spec(fields_present: bool) -> bool {
        !fields_present
    }

    pub open spec fn grouping_admitted_spec(scope_complete: bool, tags_complete: bool, native_fields_absent: bool) -> bool {
        scope_complete && tags_complete && native_fields_absent
    }

    pub open spec fn facet_inputs_admitted_spec(
        scope_complete: bool,
        tags_complete: bool,
        native_fields_absent: bool,
        category_supported: bool,
        application_present: bool,
    ) -> bool {
        grouping_admitted_spec(scope_complete, tags_complete, native_fields_absent)
            && category_supported
            && application_present
    }

    pub open spec fn application_tag_matches_spec(configured: Seq<char>, observed: Seq<char>) -> bool {
        configured == observed
    }

    pub open spec fn aws_category_code_spec(kind: Seq<char>) -> int {
        if kind == "AWS::EC2::Instance"@ {
            1
        } else if kind == "AWS::EC2::VPC"@ {
            2
        } else if kind == "AWS::S3::Bucket"@ {
            3
        } else {
            0
        }
    }

    pub open spec fn azure_category_code_spec(kind: Seq<char>) -> int {
        if kind == "Microsoft.Compute/virtualMachines"@ {
            1
        } else if kind == "Microsoft.Network/virtualNetworks"@ {
            2
        } else if kind == "Microsoft.Storage/storageAccounts"@ {
            3
        } else {
            0
        }
    }

    pub open spec fn gcp_category_code_spec(kind: Seq<char>) -> int {
        if kind == "compute.googleapis.com/Instance"@ {
            1
        } else if kind == "compute.googleapis.com/Network"@ {
            2
        } else if kind == "storage.googleapis.com/Bucket"@ {
            3
        } else {
            0
        }
    }

    pub open spec fn category_code_spec(provider: super::super::CloudProvider, kind: Seq<char>) -> int {
        if provider == super::super::CloudProvider::Aws {
            aws_category_code_spec(kind)
        } else if provider == super::super::CloudProvider::Azure {
            azure_category_code_spec(kind)
        } else if provider == super::super::CloudProvider::Gcp {
            gcp_category_code_spec(kind)
        } else {
            0
        }
    }

    proof fn exact_category_code(provider: super::super::CloudProvider, kind: &str, code: int)
        requires
            provider == super::super::CloudProvider::Aws && kind@ == "AWS::EC2::Instance"@ && code == 1 ||
            provider == super::super::CloudProvider::Aws && kind@ == "AWS::EC2::VPC"@ && code == 2 ||
            provider == super::super::CloudProvider::Aws && kind@ == "AWS::S3::Bucket"@ && code == 3 ||
            provider == super::super::CloudProvider::Azure && kind@ == "Microsoft.Compute/virtualMachines"@ && code == 1 ||
            provider == super::super::CloudProvider::Azure && kind@ == "Microsoft.Network/virtualNetworks"@ && code == 2 ||
            provider == super::super::CloudProvider::Azure && kind@ == "Microsoft.Storage/storageAccounts"@ && code == 3 ||
            provider == super::super::CloudProvider::Gcp && kind@ == "compute.googleapis.com/Instance"@ && code == 1 ||
            provider == super::super::CloudProvider::Gcp && kind@ == "compute.googleapis.com/Network"@ && code == 2 ||
            provider == super::super::CloudProvider::Gcp && kind@ == "storage.googleapis.com/Bucket"@ && code == 3,
        ensures category_code_spec(provider, kind@) == code
    {
        if provider == super::super::CloudProvider::Aws {
            assert(aws_category_code_spec(kind@) == code) by {
                reveal(aws_category_code_spec);
                reveal(application_tag_matches_spec);
            }
        } else if provider == super::super::CloudProvider::Azure {
            assert(azure_category_code_spec(kind@) == code) by {
                reveal(azure_category_code_spec);
                reveal(application_tag_matches_spec);
            }
        } else {
            assert(gcp_category_code_spec(kind@) == code) by {
                reveal(gcp_category_code_spec);
                reveal(application_tag_matches_spec);
            }
        }
        assert(category_code_spec(provider, kind@) == code) by {
            reveal(category_code_spec);
        }
    }

    proof fn unsupported_category_code(provider: super::super::CloudProvider, kind: &str)
        requires
            provider == super::super::CloudProvider::Aws && kind@ != "AWS::EC2::Instance"@ && kind@ != "AWS::EC2::VPC"@ && kind@ != "AWS::S3::Bucket"@ ||
            provider == super::super::CloudProvider::Azure && kind@ != "Microsoft.Compute/virtualMachines"@ && kind@ != "Microsoft.Network/virtualNetworks"@ && kind@ != "Microsoft.Storage/storageAccounts"@ ||
            provider == super::super::CloudProvider::Gcp && kind@ != "compute.googleapis.com/Instance"@ && kind@ != "compute.googleapis.com/Network"@ && kind@ != "storage.googleapis.com/Bucket"@,
        ensures category_code_spec(provider, kind@) == 0
    {
        if provider == super::super::CloudProvider::Aws {
            assert(aws_category_code_spec(kind@) == 0) by { reveal(aws_category_code_spec); }
        } else if provider == super::super::CloudProvider::Azure {
            assert(azure_category_code_spec(kind@) == 0) by { reveal(azure_category_code_spec); }
        } else {
            assert(gcp_category_code_spec(kind@) == 0) by { reveal(gcp_category_code_spec); }
        }
        assert(category_code_spec(provider, kind@) == 0) by { reveal(category_code_spec); }
    }
    pub open spec fn category_from_code_spec(code: int) -> Option<super::super::ResourceCategory> {
        if code == 1 {
            Some(super::super::ResourceCategory::Compute)
        } else if code == 2 {
            Some(super::super::ResourceCategory::Network)
        } else if code == 3 {
            Some(super::super::ResourceCategory::Storage)
        } else {
            None
        }
    }

    pub open spec fn resource_category_spec(provider: super::super::CloudProvider, kind: Seq<char>) -> Option<super::super::ResourceCategory> {
        category_from_code_spec(category_code_spec(provider, kind))
    }
}
