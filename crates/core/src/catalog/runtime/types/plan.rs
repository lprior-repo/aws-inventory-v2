mod skip_bindings;

use super::super::RuntimeCatalogError;
use super::{
    BindingPlan, ContextProjectionPlan, Emission, EndpointClass, EndpointPathMode, ExecutionBranch,
    IdentityPlan, IdentityTextPlan, ItemPlan, KindClassificationPlan, PagePlan,
    PayloadHeaderPolicy, PlanPurpose, PlanScope, RequestRouting, ResolvedEndpoint,
    ResourceEmissions, ResourceProjectionPlan, ReviewProvenance, RowPolicyPlan, RuntimeProtocol,
    SigningMode, TagPlan,
};
use crate::{
    inventory::{Kind, Region, RegionId},
    record::Exclusions,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::catalog::runtime) struct EndpointTemplate {
    pub(crate) url: String,
    pub(crate) signing_region: String,
    pub(crate) signing_name: String,
    pub(crate) signing_mode: SigningMode,
    pub(crate) payload_header_policy: PayloadHeaderPolicy,
    pub(crate) path_mode: EndpointPathMode,
    pub(crate) class: EndpointClass,
    pub(crate) exceptions: Box<[EndpointException]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::catalog::runtime) struct EndpointException {
    pub(crate) region: String,
    pub(crate) url: String,
    pub(crate) signing_name: String,
    pub(crate) signing_region: String,
}

impl EndpointTemplate {
    pub(crate) fn adapt_legacy_policy(&mut self, routing: &RequestRouting) {
        let route_mode = match routing {
            RequestRouting::S3 => Some(EndpointPathMode::S3),
            RequestRouting::S3MultiRegionAccessPoint { .. }
            | RequestRouting::S3Control
            | RequestRouting::S3Outposts
            | RequestRouting::S3ExpressControl => Some(EndpointPathMode::S3Control),
            RequestRouting::Regional
            | RequestRouting::FixedRegion { .. }
            | RequestRouting::Discovered { .. } => None,
        };
        self.payload_header_policy = if route_mode.is_some() || self.signing_name == "s3" {
            PayloadHeaderPolicy::Sha256
        } else {
            PayloadHeaderPolicy::Omit
        };
        let Some(mode) = route_mode else {
            self.adapt_unrouted_path_mode();
            return;
        };
        self.path_mode = mode;
    }

    fn adapt_unrouted_path_mode(&mut self) {
        if self.path_mode == EndpointPathMode::S3 || self.signing_name != "s3" {
            return;
        }
        if is_s3_control_endpoint(&self.url) {
            self.path_mode = EndpointPathMode::S3Control;
            return;
        }
        if is_s3_object_endpoint(&self.url) {
            self.path_mode = EndpointPathMode::S3;
        }
    }

    pub(crate) fn resolve(
        &self,
        region: &RegionId,
        scope: &Region,
    ) -> Result<ResolvedEndpoint, RuntimeCatalogError> {
        if let Some(exception) = self.exception(region, scope) {
            return Ok(ResolvedEndpoint {
                url: exception.url.clone(),
                signing_region: exception.signing_region.clone(),
                signing_name: exception.signing_name.clone(),
                signing_mode: self.signing_mode,
                payload_header_policy: self.payload_header_policy,
                class: self.class,
                path_mode: self.path_mode,
            });
        }
        let (url, signing_region) = match self.class {
            EndpointClass::Regional => (
                substitute_region(&self.url, region.as_str())?,
                substitute_region(&self.signing_region, region.as_str())?,
            ),
            EndpointClass::Global => (self.url.clone(), self.signing_region.clone()),
        };
        Ok(ResolvedEndpoint {
            url,
            signing_region,
            signing_name: self.signing_name.clone(),
            signing_mode: self.signing_mode,
            payload_header_policy: self.payload_header_policy,
            class: self.class,
            path_mode: self.path_mode,
        })
    }

    fn exception(&self, region: &RegionId, scope: &Region) -> Option<&EndpointException> {
        if let Some(keyed) = self
            .exceptions
            .iter()
            .find(|item| item.region == region.as_str())
        {
            return Some(keyed);
        }
        if self.class == EndpointClass::Global && *scope == Region::Global {
            return self.exceptions.iter().find(|item| item.region == "-");
        }
        None
    }
}

fn endpoint_host(url: &str) -> Option<&str> {
    let authority = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    authority.split(['/', ':', '?', '#']).next()
}

fn is_s3_control_endpoint(url: &str) -> bool {
    endpoint_host(url)
        .is_some_and(|host| host.starts_with("s3-control.") || host.starts_with("s3-control-fips."))
}

fn is_s3_object_endpoint(url: &str) -> bool {
    endpoint_host(url).is_some_and(|host| {
        host.starts_with("s3.")
            || host.starts_with("s3-fips.")
            || host.starts_with("s3-accesspoint.")
            || host.contains(".s3.")
            || host.contains(".s3-accesspoint.")
    })
}

fn substitute_region(value: &str, region: &str) -> Result<String, RuntimeCatalogError> {
    const REGION_PLACEHOLDER: &str = "{region}";
    if value.len() > 16_384 || region.len() > 63 {
        return Err(RuntimeCatalogError::Bounds);
    }
    let replaced = value.replace(REGION_PLACEHOLDER, region);
    if replaced.len() > 16_384 || replaced.contains('{') || replaced.contains('}') {
        return Err(RuntimeCatalogError::Endpoint);
    }
    Ok(replaced)
}

#[cfg(test)]
mod legacy_endpoint_policy_tests {
    use super::*;

    fn template(url: &str, signing_name: &str) -> EndpointTemplate {
        EndpointTemplate {
            url: url.to_owned(),
            signing_region: "{region}".to_owned(),
            signing_name: signing_name.to_owned(),
            signing_mode: SigningMode::SigV4,
            payload_header_policy: PayloadHeaderPolicy::Omit,
            path_mode: EndpointPathMode::Standard,
            class: EndpointClass::Regional,
            exceptions: Box::default(),
        }
    }

    #[test]
    fn legacy_endpoint_policy_uses_route_and_signer_evidence() {
        for routing in [
            RequestRouting::S3,
            RequestRouting::S3MultiRegionAccessPoint {
                region: "us-west-2".to_owned(),
            },
            RequestRouting::S3Control,
            RequestRouting::S3Outposts,
            RequestRouting::S3ExpressControl,
        ] {
            let expected_path_mode = if matches!(&routing, RequestRouting::S3) {
                EndpointPathMode::S3
            } else {
                EndpointPathMode::S3Control
            };
            let mut endpoint = template("https://service.{region}.example", "modeled");
            endpoint.adapt_legacy_policy(&routing);
            assert_eq!(endpoint.payload_header_policy, PayloadHeaderPolicy::Sha256);
            assert_eq!(endpoint.path_mode, expected_path_mode);
        }

        let mut s3_signer = template("https://s3.{region}.example", "s3");
        s3_signer.adapt_legacy_policy(&RequestRouting::Regional);
        assert_eq!(s3_signer.payload_header_policy, PayloadHeaderPolicy::Sha256);
        assert_eq!(s3_signer.path_mode, EndpointPathMode::S3);

        let mut s3_control = template("https://s3-control.{region}.example", "s3");
        s3_control.adapt_legacy_policy(&RequestRouting::Regional);
        assert_eq!(s3_control.path_mode, EndpointPathMode::S3Control);

        let mut other = template("https://ec2.{region}.example", "ec2");
        other.adapt_legacy_policy(&RequestRouting::Regional);
        assert_eq!(other.payload_header_policy, PayloadHeaderPolicy::Omit);
        assert_eq!(other.path_mode, EndpointPathMode::Standard);
    }
}

#[derive(Clone)]
pub(in crate::catalog::runtime) struct PlanParts<'a> {
    pub(crate) service_name: Box<str>,
    pub(crate) operation_name: Box<str>,
    pub(crate) quota_group: Option<Box<str>>,
    pub(crate) service: crate::catalog::Service<'a>,
    pub(crate) operation: crate::catalog::Operation<'a>,
    pub(crate) kind: Kind,
    pub(crate) scope: PlanScope,
    pub(crate) items: ItemPlan,
    pub(crate) identity: IdentityPlan,
    pub(crate) tags: Option<TagPlan>,
    pub(crate) bindings: Box<[BindingPlan]>,
    pub(crate) skips: Box<[Box<str>]>,
    pub(crate) pagination: PagePlan,
    pub(crate) exclusions: Exclusions,
    pub(crate) endpoint: EndpointTemplate,
    pub(crate) review: ReviewProvenance,
    pub(crate) purpose: PlanPurpose,
    pub(crate) protocol: RuntimeProtocol,
    pub(crate) facet_precedence: u16,
    pub(crate) routing: RequestRouting,
    pub(crate) branches: Box<[ExecutionBranch]>,
    pub(crate) projection: Option<ResourceProjectionPlan>,
    pub(crate) classification: Option<KindClassificationPlan>,
    pub(crate) emission: Emission,
    pub(crate) resources: ResourceEmissions,
    pub(crate) identity_text: Box<[(Box<str>, IdentityTextPlan<'a>)]>,
    pub(crate) row_policy: RowPolicyPlan,
    pub(crate) context_projection: ContextProjectionPlan,
    pub(crate) excluded_members: crate::record::MemberExclusions,
}

#[derive(Clone)]
pub struct CallablePlan<'a> {
    parts: PlanParts<'a>,
}

impl<'a> CallablePlan<'a> {
    #[must_use]
    pub fn explicit_quota_group(&self) -> Option<&str> {
        self.parts.quota_group.as_deref()
    }

    #[must_use]
    pub fn quota_group(&self) -> &str {
        let Some(group) = self.explicit_quota_group() else {
            return &self.parts.service_name;
        };
        group
    }

    #[must_use]
    pub fn skips(&self) -> &[Box<str>] {
        &self.parts.skips
    }

    #[must_use]
    pub const fn excluded_members(&self) -> crate::record::MemberExclusions {
        self.parts.excluded_members
    }

    pub(in crate::catalog::runtime) fn execution_scopes(
        &self,
    ) -> impl Iterator<Item = Option<&ExecutionBranch>> {
        self.branches()
            .iter()
            .map(Some)
            .chain(self.branches().is_empty().then_some(None))
    }

    pub(in crate::catalog::runtime) fn all_bindings(&self) -> impl Iterator<Item = &BindingPlan> {
        self.bindings().iter().chain(
            self.branches()
                .iter()
                .flat_map(|branch| branch.bindings.iter()),
        )
    }

    pub fn effective_bindings<'p>(
        &'p self,
        branch: Option<&'p ExecutionBranch>,
    ) -> impl Iterator<Item = &'p BindingPlan> {
        self.bindings()
            .iter()
            .filter(move |binding| {
                !branch.is_some_and(|stage| {
                    stage
                        .bindings
                        .iter()
                        .any(|overridden| overridden.path == binding.path)
                })
            })
            .chain(branch.into_iter().flat_map(|stage| stage.bindings.iter()))
    }

    #[must_use]
    pub fn effective_emission(&self, branch: Option<&ExecutionBranch>) -> Emission {
        let Some(emission) = branch.and_then(|stage| stage.emission) else {
            return self.emission();
        };
        emission
    }
    pub(in crate::catalog::runtime) const fn new(parts: PlanParts<'a>) -> Self {
        Self { parts }
    }

    #[must_use]
    pub const fn facet_precedence(&self) -> u16 {
        self.parts.facet_precedence
    }

    pub(crate) const fn set_facet_precedence(&mut self, precedence: u16) {
        self.parts.facet_precedence = precedence;
    }

    pub(crate) fn set_tag_endpoint_parent_kinds(
        &mut self,
        operation: &str,
        accepted_kinds: Box<[Kind]>,
    ) -> Result<(), RuntimeCatalogError> {
        let PlanPurpose::TagEndpoint(endpoint) = &mut self.parts.purpose else {
            return Err(RuntimeCatalogError::Capability);
        };
        let parent = endpoint
            .parents
            .iter_mut()
            .find(|parent| parent.operation.as_ref() == operation)
            .ok_or(RuntimeCatalogError::Capability)?;
        parent.accepted_kinds = accepted_kinds;
        Ok(())
    }

    #[must_use]
    pub const fn routing(&self) -> &RequestRouting {
        &self.parts.routing
    }

    #[must_use]
    pub const fn branches(&self) -> &[ExecutionBranch] {
        &self.parts.branches
    }

    #[must_use]
    pub const fn projection(&self) -> Option<&ResourceProjectionPlan> {
        self.parts.projection.as_ref()
    }

    #[must_use]
    pub const fn classification(&self) -> Option<&KindClassificationPlan> {
        self.parts.classification.as_ref()
    }

    #[must_use]
    pub const fn emission(&self) -> Emission {
        self.parts.emission
    }
    #[must_use]
    pub const fn resource_emissions(&self) -> &ResourceEmissions {
        &self.parts.resources
    }
    #[must_use]
    pub const fn row_policy(&self) -> &RowPolicyPlan {
        &self.parts.row_policy
    }

    #[must_use]
    pub const fn context_projection(&self) -> &ContextProjectionPlan {
        &self.parts.context_projection
    }

    #[must_use]
    pub const fn service(&self) -> crate::catalog::Service<'a> {
        self.parts.service
    }

    #[must_use]
    pub const fn operation(&self) -> crate::catalog::Operation<'a> {
        self.parts.operation
    }

    #[must_use]
    pub const fn kind(&self) -> &Kind {
        &self.parts.kind
    }

    #[must_use]
    pub const fn scope(&self) -> PlanScope {
        self.parts.scope
    }

    #[must_use]
    pub const fn items(&self) -> &ItemPlan {
        &self.parts.items
    }

    #[must_use]
    pub const fn identity(&self) -> &IdentityPlan {
        &self.parts.identity
    }

    pub fn identity_text(
        &self,
        emission_key: &str,
    ) -> Result<&IdentityTextPlan<'a>, RuntimeCatalogError> {
        self.parts
            .identity_text
            .iter()
            .find(|(key, _)| key.as_ref() == emission_key)
            .map(|(_, plan)| plan)
            .ok_or(RuntimeCatalogError::Capability)
    }

    #[must_use]
    pub const fn tags(&self) -> Option<&TagPlan> {
        self.parts.tags.as_ref()
    }

    #[must_use]
    pub const fn bindings(&self) -> &[BindingPlan] {
        &self.parts.bindings
    }

    #[must_use]
    pub const fn pagination(&self) -> &PagePlan {
        &self.parts.pagination
    }

    #[must_use]
    pub const fn hash_exclusions(&self) -> &Exclusions {
        &self.parts.exclusions
    }

    #[must_use]
    pub const fn review(&self) -> &ReviewProvenance {
        &self.parts.review
    }

    #[must_use]
    pub const fn purpose(&self) -> &PlanPurpose {
        &self.parts.purpose
    }

    #[must_use]
    pub const fn protocol(&self) -> RuntimeProtocol {
        self.parts.protocol
    }

    pub fn http(&self) -> Result<Option<crate::catalog::HttpOperation<'a>>, RuntimeCatalogError> {
        self.parts
            .operation
            .http()
            .map_err(RuntimeCatalogError::Catalog)
    }

    pub fn endpoint(
        &self,
        region: &RegionId,
        scope: &Region,
    ) -> Result<ResolvedEndpoint, RuntimeCatalogError> {
        self.parts.endpoint.resolve(region, scope)
    }
    #[must_use]
    pub const fn signing_mode(&self) -> SigningMode {
        self.parts.endpoint.signing_mode
    }
    #[must_use]
    pub fn endpoint_signing_name(&self) -> &str {
        &self.parts.endpoint.signing_name
    }

    #[must_use]
    pub const fn payload_header_policy(&self) -> PayloadHeaderPolicy {
        self.parts.endpoint.payload_header_policy
    }

    #[must_use]
    pub const fn endpoint_path_mode(&self) -> EndpointPathMode {
        self.parts.endpoint.path_mode
    }

    #[must_use]
    pub const fn endpoint_class(&self) -> EndpointClass {
        self.parts.endpoint.class
    }

    #[must_use]
    pub fn service_name(&self) -> &str {
        &self.parts.service_name
    }

    #[must_use]
    pub fn operation_name(&self) -> &str {
        &self.parts.operation_name
    }
}
