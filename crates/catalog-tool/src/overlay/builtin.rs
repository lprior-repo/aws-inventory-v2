mod cloudfront;
mod cloudwatch;
mod dynamodb;
mod ec2;
mod ecs;
mod eks;
mod elastic_load_balancing_v2;
mod family_a_c;
use super::model_defer::DiagnosticFormat;

pub(super) fn model_deferrals()
-> impl Iterator<Item = (&'static str, &'static [&'static str], DiagnosticFormat)> {
    family_a_c::MODEL_DEFERRALS
        .iter()
        .map(|&(service, names)| (service, names, DiagnosticFormat::ModelExcerpt))
        .chain(
            family_d_f::MODEL_DEFERRALS
                .iter()
                .map(|&(service, names)| (service, names, DiagnosticFormat::PinnedFirstSentence)),
        )
        .chain(family_q_s::model_deferrals())
}
mod family_d_f;
mod family_g_k;
mod family_l_p;
mod family_q_s;
mod family_t_z;
mod generation_blockers;
mod iam;
mod kms;
mod lambda;
mod lowering;
mod organizations;
mod rds;
mod route_53;
mod s3;
mod sfn;
mod sns;
mod sqs;
mod sts;

#[cfg(test)]
mod tests;

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    let mut overlays = primary()?;
    overlays.extend(family_a_c::overlays()?);
    overlays.extend(family_d_f::overlays()?);
    overlays.extend(family_g_k::overlays()?);
    overlays.extend(family_l_p::overlays()?);
    overlays.extend(family_q_s::overlays()?);
    overlays.extend(family_t_z::overlays()?);
    overlays.sort_unstable_by(|left, right| left.service().cmp(right.service()));
    generation_blockers::apply(&mut overlays);
    Ok(overlays)
}

fn primary() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        cloudfront::overlay()?,
        cloudwatch::overlay()?,
        dynamodb::overlay()?,
        ec2::overlay()?,
        ecs::overlay()?,
        eks::overlay()?,
        elastic_load_balancing_v2::overlay()?,
        iam::overlay()?,
        kms::overlay()?,
        lambda::overlay()?,
        organizations::overlay()?,
        rds::overlay()?,
        route_53::overlay()?,
        s3::overlay()?,
        sfn::overlay()?,
        sns::overlay()?,
        sqs::overlay()?,
        sts::overlay()?,
    ])
}

use super::{
    ItemSelector, MemberPath, NameError, OperationName, OperationOverlay, ServiceOverlay,
    TagEndpoint, TagEndpointParent, TagEndpointRequest, TagEndpointSelector,
};
use std::collections::BTreeMap;
use std::sync::LazyLock;

type ReviewedRouting = BTreeMap<String, BTreeMap<String, super::RequestRouting>>;

static REVIEWED_ROUTING: LazyLock<Result<ReviewedRouting, NameError>> = LazyLock::new(|| {
    overlays().map(|services| {
        services
            .into_iter()
            .map(|service| {
                let routes = service
                    .operations
                    .into_iter()
                    .filter_map(|(operation, entry)| {
                        (entry.routing != super::RequestRouting::Regional)
                            .then_some((operation.to_string(), entry.routing))
                    })
                    .collect();
                (service.service, routes)
            })
            .collect()
    })
});

pub(super) fn reviewed_routing(
    service: &str,
    operation: &str,
) -> Result<Option<super::RequestRouting>, super::OverlayError> {
    match &*REVIEWED_ROUTING {
        Ok(routes) => Ok(routes
            .get(service)
            .and_then(|item_routes| item_routes.get(operation))
            .cloned()),
        Err(error) => Err(super::OverlayError::Name(error.clone())),
    }
}

fn member_tag_endpoint(
    input: &str,
    output: &str,
    fields: &Option<(&str, &str)>,
    parents: &[(&str, &str)],
) -> Result<TagEndpoint, NameError> {
    let inner_parents = parents
        .iter()
        .map(|(operation, field)| {
            Ok(TagEndpointParent {
                operation: name(operation)?,
                request: TagEndpointRequest::Member {
                    input: path(input)?,
                    parent: path(field)?,
                },
            })
        })
        .collect::<Result<Vec<_>, NameError>>()?;
    let selector = match fields {
        Some((key, value)) => TagEndpointSelector::List {
            path: path(output)?,
            key: path(key)?,
            value: path(value)?,
        },
        None => TagEndpointSelector::Map {
            path: path(output)?,
        },
    };
    Ok(TagEndpoint {
        parents: inner_parents,
        selector,
    })
}

pub(super) fn empty() -> OperationOverlay {
    OperationOverlay::default()
}

pub(super) fn service(
    service: &str,
    operations: Vec<(&str, OperationOverlay)>,
) -> Result<ServiceOverlay, NameError> {
    use inventory_core::catalog::runtime::EvidenceStatus;

    validate_service(service, operations.len())?;
    let resolved_operations = operation_map(service, operations)?;
    let format = if resolved_operations.iter().any(|(_, operation)| {
        operation
            .items
            .as_ref()
            .is_some_and(|items| matches!(items, ItemSelector::Nested(_)))
    }) {
        2
    } else {
        1
    };
    super::policy::validate(&resolved_operations)?;
    Ok(ServiceOverlay {
        service: service.to_owned(),
        format,
        reviewed: "2026-11-15".to_owned(),
        reviewer: "Automated pinned-model review".to_owned(),
        evidence: super::ReviewEvidence {
            machine_reviewed: EvidenceStatus::Recorded,
            manually_reviewed: EvidenceStatus::NotRecorded,
            fixture_tested: EvidenceStatus::NotRecorded,
            emulator_tested: EvidenceStatus::NotRecorded,
        },
        operations: resolved_operations,
        origin: BTreeMap::new(),
    })
}

fn validate_service(service: &str, count: usize) -> Result<(), NameError> {
    if !service.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        || !service
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || count > super::MAX_OPERATIONS
    {
        return Err(NameError {
            value: service.to_owned(),
        });
    }
    Ok(())
}

fn operation_map(
    service: &str,
    operations: Vec<(&str, OperationOverlay)>,
) -> Result<BTreeMap<OperationName, OperationOverlay>, NameError> {
    operations
        .into_iter()
        .try_fold(BTreeMap::new(), |mut result, (key, value)| {
            let resolved_key = name(key)?;
            if result.insert(resolved_key.clone(), value).is_some() {
                return Err(NameError {
                    value: format!("{service}/{resolved_key}: duplicate operation"),
                });
            }
            Ok(result)
        })
}

pub(super) fn path(value: &str) -> Result<MemberPath, NameError> {
    MemberPath::selected(value)
}

pub(super) fn name(value: &str) -> Result<OperationName, NameError> {
    OperationName::new(value)
}

pub(super) fn exclude_members(
    service: &mut ServiceOverlay,
    operation: &str,
    members: &[&str],
) -> Result<(), NameError> {
    let plan = service
        .operations
        .get_mut(&name(operation)?)
        .ok_or_else(|| NameError {
            value: format!("{}/{operation}: operation absent", service.service),
        })?;
    plan.exclude_response_members = members
        .iter()
        .map(|member| path(member))
        .collect::<Result<_, _>>()?;
    Ok(())
}
