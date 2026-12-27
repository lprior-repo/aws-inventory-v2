use super::super::{name, path};
use super::policy::{Group, Id, Resource, compile};
use crate::overlay::{
    Paginator, Scope, TagEndpoint, TagEndpointParent, TagEndpointRequest, TagEndpointSelector,
};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CopyImageSet",
            "CreateDatastore",
            "DeleteDatastore",
            "DeleteImageSet",
            "StartDICOMImportJob",
            "TagResource",
            "UntagResource",
            "UpdateImageSetMetadata",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["GetDICOMImportJob"], "datastoreId, jobId"),
    Group::context(&["ListDICOMImportJobs", "SearchImageSets"], "datastoreId"),
    Group::deny(
        &["GetImageFrame", "GetImageSet", "GetImageSetMetadata"],
        DenyReason::Content,
    ),
    Group::context(&["ListImageSetVersions"], "datastoreId, imageSetId"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListDatastores",
        "datastoreSummaries",
        Id::PreferArn(
            "datastoreArn",
            "arn:{partition}:medical-imaging:{region}:{account}:datastore/{datastoreId}",
            "HealthImaging datastore ARNs use the required datastoreId under the trusted partition, region and account; the same datastoreArn identifies list and metadata detail responses.",
        ),
        Some(("nextToken", "nextToken")),
        &[
            "datastoreId",
            "datastoreName",
            "datastoreStatus",
            "datastoreArn",
        ],
        None,
    ),
    Resource {
        bindings: &[("datastoreId", "ListDatastores", "datastoreId")],
        ..Resource::regional_inventory(
            "GetDatastore",
            "datastoreProperties",
            Id::PreferArn(
                "datastoreArn",
                "arn:{partition}:medical-imaging:{region}:{account}:datastore/{datastoreId}",
                "GetDatastore returns the same datastore resource as ListDatastores; when its optional datastoreArn is absent, required datastoreId and trusted context construct its canonical ARN.",
            ),
            None,
            &[
                "datastoreId",
                "datastoreName",
                "datastoreStatus",
                "datastoreArn",
                "kmsKeyArn",
            ],
            None,
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut inventory = compile("medical-imaging", GROUPS, RESOURCES)?;
    let tags = TagEndpoint {
        parents: vec![TagEndpointParent {
            operation: name("ListDatastores")?,
            request: TagEndpointRequest::Owner {
                input: path("resourceArn")?,
            },
        }],
        selector: TagEndpointSelector::Map {
            path: path("tags")?,
        },
    }
    .operation(Scope::Region, Paginator::None)?;
    inventory
        .operations
        .insert(name("ListTagsForResource")?, tags);
    Ok(inventory)
}
