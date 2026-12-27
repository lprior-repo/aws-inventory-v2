use super::super::{name, path};
use super::policy::{Group, Id, Resource, compile};
use crate::overlay::{
    Paginator, Scope, TagEndpoint, TagEndpointParent, TagEndpointRequest, TagEndpointSelector,
};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CopyImageSet, CreateDatastore, DeleteDatastore, DeleteImageSet, StartDICOMImportJob,
        TagResource, UntagResource, UpdateImageSetMetadata,
    ],
    context("datastoreId, jobId") => [GetDICOMImportJob],
    context("datastoreId") => [ListDICOMImportJobs, SearchImageSets],
    deny(DenyReason::Content) => [GetImageFrame, GetImageSet, GetImageSetMetadata],
    context("datastoreId, imageSetId") => [ListImageSetVersions],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListDatastores", "datastoreSummaries", Id::PreferArn(
            "datastoreArn",
            "arn:{partition}:medical-imaging:{region}:{account}:datastore/{datastoreId}",
            "HealthImaging datastore ARNs use the required datastoreId under the trusted partition, region and account; the same datastoreArn identifies list and metadata detail responses.",
        ), LowerNext,
        &["datastoreId", "datastoreName", "datastoreStatus", "datastoreArn"]),
    Resource {
        bindings: &[("datastoreId", "ListDatastores", "datastoreId")],
        ..inventory!(Region "GetDatastore", "datastoreProperties", Id::PreferArn(
                "datastoreArn",
                "arn:{partition}:medical-imaging:{region}:{account}:datastore/{datastoreId}",
                "GetDatastore returns the same datastore resource as ListDatastores; when its optional datastoreArn is absent, required datastoreId and trusted context construct its canonical ARN.",
            ), None,
            &["datastoreId", "datastoreName", "datastoreStatus", "datastoreArn", "kmsKeyArn"])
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
