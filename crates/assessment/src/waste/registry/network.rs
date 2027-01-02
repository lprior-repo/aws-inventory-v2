use super::{Context, Disposition};
use crate::waste::registry::snapshots::{field, item_shape, member};
use inventory_core::{
    catalog::{Target, runtime::RuntimeCatalog},
    inventory::ResourceKey,
    record::{FieldId, MapRef, Record, ValueRef},
};
use std::collections::{BTreeMap, BTreeSet};

const ELBV2: &str = "elastic-load-balancing-v2";
const EC2: &str = "ec2";
const RESOLVER: &str = "route53resolver";
const ASG: &str = "auto-scaling";

#[cfg(test)]
const LB_KIND: &str = "AWS::ElasticLoadBalancingV2::LoadBalancer";
const LISTENER_KIND: &str = "AWS::ElasticLoadBalancingV2::Listener";
const TARGET_GROUP_KIND: &str = "AWS::ElasticLoadBalancingV2::TargetGroup";
const RULE_KIND: &str = "AWS::ElasticLoadBalancingV2::Rule";
const ROUTE_TABLE_KIND: &str = "AWS::EC2::RouteTable";
const NAT_KIND: &str = "AWS::EC2::NatGateway";
#[cfg(test)]
const TGW_KIND: &str = "AWS::EC2::TransitGateway";
const TGW_ATTACHMENT_KIND: &str = "AWS::EC2::TransitGatewayAttachment";
#[cfg(test)]
const VPC_ENDPOINT_KIND: &str = "AWS::EC2::VpcEndpoint";
#[cfg(test)]
const RESOLVER_ENDPOINT_KIND: &str = "AWS::Route53Resolver::ResolverEndpoint";
const RESOLVER_RULE_KIND: &str = "AWS::Route53Resolver::ResolverRule";
const ASG_KIND: &str = "AWS::AutoScaling::AutoScalingGroup";

fn item_field(
    catalog: &RuntimeCatalog<'_>,
    service: &str,
    operation: &str,
    name: &str,
) -> Option<FieldId> {
    let plan = catalog.lookup(service, operation)?;
    let emission = plan.resource_emissions().primary();
    let item = item_shape(plan, emission)?;
    let svc = plan.service();
    member(&svc, item, name).map(|m| m.id)
}

fn list_pair_field(
    catalog: &RuntimeCatalog<'_>,
    service: &str,
    operation: &str,
    list_name: &str,
    member_name: &str,
) -> Option<(FieldId, FieldId)> {
    let plan = catalog.lookup(service, operation)?;
    let emission = plan.resource_emissions().primary();
    let item = item_shape(plan, emission)?;
    let svc = plan.service();
    let list_member = member(&svc, item, list_name)?;
    let Target::Shape(list_shape) = list_member.target else {
        return None;
    };
    let element = svc.shape(list_shape).ok()??.element().ok()??;
    member(&svc, element, member_name).map(|m| (list_member.id, m.id))
}

#[derive(Clone, Copy)]
struct ForwardFields {
    outer: FieldId,
    forward_config: FieldId,
    inner_list: FieldId,
    member: FieldId,
}

fn forward_field(
    catalog: &RuntimeCatalog<'_>,
    service: &str,
    operation: &str,
    outer_list: &str,
    inner_list: &str,
    member_name: &str,
) -> Option<ForwardFields> {
    let plan = catalog.lookup(service, operation)?;
    let emission = plan.resource_emissions().primary();
    let item = item_shape(plan, emission)?;
    let svc = plan.service();
    let outer = member(&svc, item, outer_list)?;
    let Target::Shape(outer_shape) = outer.target else {
        return None;
    };
    let element = svc.shape(outer_shape).ok()??.element().ok()??;
    let forward_config = member(&svc, element, "ForwardConfig")?;
    let Target::Shape(inner_shape) = forward_config.target else {
        return None;
    };
    let inner_list_member = member(&svc, Target::Shape(inner_shape), inner_list)?;
    let Target::Shape(inner_list_shape) = inner_list_member.target else {
        return None;
    };
    let inner_element = svc.shape(inner_list_shape).ok()??.element().ok()??;
    member(&svc, inner_element, member_name).map(|m| ForwardFields {
        outer: outer.id,
        forward_config: forward_config.id,
        inner_list: inner_list_member.id,
        member: m.id,
    })
}

fn text_field<'a>(root: MapRef<'a>, id: FieldId) -> Option<&'a str> {
    match field(root, id) {
        Some(ValueRef::Text(text)) => Some(text),
        _ => None,
    }
}

fn collect_list_text<'a>(
    root: MapRef<'a>,
    list_id: FieldId,
    mut visit: impl FnMut(MapRef<'a>) -> Option<&'a str>,
) -> (BTreeSet<&'a str>, bool) {
    let mut out = BTreeSet::new();
    let mut bad = false;
    match field(root, list_id) {
        Some(ValueRef::List(list)) => {
            let Ok(entries) = list.try_iter() else {
                bad = true;
                return (out, bad);
            };
            for entry in entries {
                match entry {
                    Ok(ValueRef::Map(map)) => {
                        if let Some(text) = visit(map) {
                            out.insert(text);
                        }
                    }
                    _ => bad = true,
                }
            }
        }
        Some(_) => bad = true,
        None => {}
    }
    (out, bad)
}

fn list_text_set<'a>(root: MapRef<'a>, id: FieldId) -> (BTreeSet<&'a str>, bool) {
    let mut out = BTreeSet::new();
    let mut bad = false;
    match field(root, id) {
        Some(ValueRef::List(list)) => {
            let Ok(entries) = list.try_iter() else {
                bad = true;
                return (out, bad);
            };
            for entry in entries {
                match entry {
                    Ok(ValueRef::Text(text)) => {
                        out.insert(text);
                    }
                    _ => bad = true,
                }
            }
        }
        Some(_) => bad = true,
        None => {}
    }
    (out, bad)
}

fn forward_text_set<'a>(root: MapRef<'a>, f: ForwardFields) -> (BTreeSet<&'a str>, bool) {
    let mut out = BTreeSet::new();
    let mut bad = false;
    match field(root, f.outer) {
        Some(ValueRef::List(list)) => {
            let Ok(entries) = list.try_iter() else {
                bad = true;
                return (out, bad);
            };
            for entry in entries {
                match entry {
                    Ok(ValueRef::Map(action)) => match field(action, f.forward_config) {
                        Some(ValueRef::Map(config)) => {
                            let (set, bad_inner) =
                                collect_list_text(config, f.inner_list, |entry| {
                                    text_field(entry, f.member)
                                });
                            out.extend(set);
                            bad |= bad_inner;
                        }
                        Some(_) => bad = true,
                        None => {}
                    },
                    _ => bad = true,
                }
            }
        }
        Some(_) => bad = true,
        None => {}
    }
    (out, bad)
}

fn collect_list_text_optional<'a>(
    root: MapRef<'a>,
    list_id: FieldId,
    mut visit: impl FnMut(MapRef<'a>) -> Option<Option<&'a str>>,
) -> (BTreeSet<&'a str>, bool) {
    let mut out = BTreeSet::new();
    let mut bad = false;
    match field(root, list_id) {
        Some(ValueRef::List(list)) => {
            let Ok(entries) = list.try_iter() else {
                bad = true;
                return (out, bad);
            };
            for entry in entries {
                match entry {
                    Ok(ValueRef::Map(map)) => match visit(map) {
                        Some(Some(text)) => {
                            out.insert(text);
                        }
                        Some(None) => bad = true,
                        None => {}
                    },
                    _ => bad = true,
                }
            }
        }
        Some(_) => bad = true,
        None => {}
    }
    (out, bad)
}

fn present_text<'a>(root: MapRef<'a>, id: FieldId) -> Option<Option<&'a str>> {
    match field(root, id) {
        Some(ValueRef::Text(text)) => Some(Some(text)),
        Some(_) => Some(None),
        None => None,
    }
}

pub(super) struct Inventory<'a> {
    lb: Option<LBFields>,
    target_groups: Option<TGFields>,
    nat: Option<NatFields>,
    tgw: Option<TGWFields>,
    vpc_endpoint: Option<VPEFields>,
    resolver: Option<ResolverFields>,
    scoped: BTreeMap<(&'a str, &'a str), Refs<'a>>,
}

struct LBFields {
    lb_arn: FieldId,
}

struct ListenerFields {
    lb_arn: FieldId,
    action_tg: (FieldId, FieldId),
    action_type: (FieldId, FieldId),
    forward_tg: ForwardFields,
}

struct TGFields {
    lb_arns: FieldId,
    tg_arn: FieldId,
}

struct RuleFields {
    action_tg: (FieldId, FieldId),
    forward_tg: ForwardFields,
}

struct NatFields {
    id: FieldId,
    state: FieldId,
}

struct RouteFields {
    nat_id: (FieldId, FieldId),
    gateway_id: (FieldId, FieldId),
}

struct TGWFields {
    id: FieldId,
    attach_tgw: FieldId,
    attach_state: FieldId,
}

struct VPEFields {
    id: FieldId,
    type_: FieldId,
}

struct ResolverFields {
    ep_id: FieldId,
    direction: FieldId,
    rule_ep_id: FieldId,
}

struct ASGFields {
    tg_arns: FieldId,
}

#[derive(Default)]
struct Refs<'a> {
    lb_listeners: BTreeSet<&'a str>,
    lb_redirect_listeners: BTreeSet<&'a str>,
    tg_lb_arns: BTreeSet<&'a str>,
    listener_tg_arns: BTreeSet<&'a str>,
    rule_tg_arns: BTreeSet<&'a str>,
    nat_ids: BTreeSet<&'a str>,
    route_nat_ids: BTreeSet<&'a str>,
    route_gateway_ids: BTreeSet<&'a str>,
    tgw_attach_ids: BTreeSet<&'a str>,
    resolver_rule_ep_ids: BTreeSet<&'a str>,
    asg_tg_arns: BTreeSet<&'a str>,
    lb_unreadable: bool,
    tg_unreadable: bool,
    listener_unreadable: bool,
    rule_unreadable: bool,
    route_unreadable: bool,
    route_nat_unreadable: bool,
    route_gateway_unreadable: bool,
    tgw_unreadable: bool,
    resolver_unreadable: bool,
    asg_unreadable: bool,
    incomplete_ops: BTreeSet<(&'static str, &'static str)>,
}

impl<'a> Inventory<'a> {
    pub(super) fn build(
        catalog: &'a RuntimeCatalog<'a>,
        records: &'a [(ResourceKey, Record)],
        complete: impl Fn(&ResourceKey, &str, &str) -> bool,
    ) -> Option<Self> {
        let lb = item_field(catalog, ELBV2, "DescribeLoadBalancers", "LoadBalancerArn")
            .map(|lb_arn| LBFields { lb_arn });
        let listeners = item_field(catalog, ELBV2, "DescribeListeners", "LoadBalancerArn")
            .and_then(|lb_arn| {
                list_pair_field(
                    catalog,
                    ELBV2,
                    "DescribeListeners",
                    "DefaultActions",
                    "TargetGroupArn",
                )
                .and_then(|action_tg| {
                    list_pair_field(
                        catalog,
                        ELBV2,
                        "DescribeListeners",
                        "DefaultActions",
                        "Type",
                    )
                    .and_then(|action_type| {
                        forward_field(
                            catalog,
                            ELBV2,
                            "DescribeListeners",
                            "DefaultActions",
                            "TargetGroups",
                            "TargetGroupArn",
                        )
                        .map(|forward_tg| ListenerFields {
                            lb_arn,
                            action_tg,
                            action_type,
                            forward_tg,
                        })
                    })
                })
            });
        let target_groups = item_field(catalog, ELBV2, "DescribeTargetGroups", "LoadBalancerArns")
            .and_then(|lb_arns| {
                item_field(catalog, ELBV2, "DescribeTargetGroups", "TargetGroupArn")
                    .map(|tg_arn| TGFields { lb_arns, tg_arn })
            });
        let rules = list_pair_field(catalog, ELBV2, "DescribeRules", "Actions", "TargetGroupArn")
            .and_then(|action_tg| {
                list_pair_field(catalog, ELBV2, "DescribeRules", "Actions", "Type").and_then(|_| {
                    forward_field(
                        catalog,
                        ELBV2,
                        "DescribeRules",
                        "Actions",
                        "TargetGroups",
                        "TargetGroupArn",
                    )
                    .map(|forward_tg| RuleFields {
                        action_tg,
                        forward_tg,
                    })
                })
            });
        let nat = item_field(catalog, EC2, "DescribeNatGateways", "NatGatewayId").and_then(|id| {
            item_field(catalog, EC2, "DescribeNatGateways", "State")
                .map(|state| NatFields { id, state })
        });
        let route_tables = list_pair_field(
            catalog,
            EC2,
            "DescribeRouteTables",
            "Routes",
            "NatGatewayId",
        )
        .and_then(|nat_id| {
            list_pair_field(catalog, EC2, "DescribeRouteTables", "Routes", "GatewayId")
                .map(|gateway_id| RouteFields { nat_id, gateway_id })
        });
        let tgw = item_field(catalog, EC2, "DescribeTransitGateways", "TransitGatewayId").and_then(
            |id| {
                item_field(
                    catalog,
                    EC2,
                    "DescribeTransitGatewayAttachments",
                    "TransitGatewayId",
                )
                .and_then(|attach_tgw| {
                    item_field(catalog, EC2, "DescribeTransitGatewayAttachments", "State").map(
                        |attach_state| TGWFields {
                            id,
                            attach_tgw,
                            attach_state,
                        },
                    )
                })
            },
        );
        let vpc_endpoint = item_field(catalog, EC2, "DescribeVpcEndpoints", "VpcEndpointId")
            .and_then(|id| {
                item_field(catalog, EC2, "DescribeVpcEndpoints", "VpcEndpointType")
                    .map(|type_| VPEFields { id, type_ })
            });
        let resolver =
            item_field(catalog, RESOLVER, "ListResolverEndpoints", "Id").and_then(|ep_id| {
                item_field(catalog, RESOLVER, "ListResolverEndpoints", "Direction").and_then(
                    |direction| {
                        item_field(catalog, RESOLVER, "ListResolverRules", "ResolverEndpointId")
                            .map(|rule_ep_id| ResolverFields {
                                ep_id,
                                direction,
                                rule_ep_id,
                            })
                    },
                )
            });
        let asg = item_field(catalog, ASG, "DescribeAutoScalingGroups", "TargetGroupARNs")
            .map(|tg_arns| ASGFields { tg_arns });
        let mut scoped: BTreeMap<(&str, &str), Refs> = BTreeMap::new();
        for (resource, _record) in records {
            let op: Option<(&'static str, &'static str)> = match resource.kind.as_str() {
                LISTENER_KIND => Some((ELBV2, "DescribeListeners")),
                TARGET_GROUP_KIND => Some((ELBV2, "DescribeTargetGroups")),
                RULE_KIND => Some((ELBV2, "DescribeRules")),
                ROUTE_TABLE_KIND => Some((EC2, "DescribeRouteTables")),
                TGW_ATTACHMENT_KIND => Some((EC2, "DescribeTransitGatewayAttachments")),
                RESOLVER_RULE_KIND => Some((RESOLVER, "ListResolverRules")),
                ASG_KIND => Some((ASG, "DescribeAutoScalingGroups")),
                _ => None,
            };
            if let Some((svc, op)) = op
                && !complete(resource, svc, op)
            {
                scoped
                    .entry(scope(resource))
                    .or_default()
                    .incomplete_ops
                    .insert((svc, op));
            }
        }
        for (resource, record) in records {
            let refs = scoped.entry(scope(resource)).or_default();
            match resource.kind.as_str() {
                LISTENER_KIND if complete(resource, ELBV2, "DescribeListeners") => {
                    if let Some(f) = &listeners {
                        let root = record.root();
                        if let Some(arn) = text_field(root, f.lb_arn) {
                            refs.lb_listeners.insert(arn);
                        } else if field(root, f.lb_arn).is_some() {
                            refs.lb_unreadable = true;
                        }
                        let (tgs, bad) =
                            collect_list_text_optional(root, f.action_tg.0, |action| {
                                present_text(action, f.action_tg.1)
                            });
                        refs.listener_tg_arns.extend(tgs);
                        refs.listener_unreadable |= bad;
                        let (fwd, bad) = forward_text_set(root, f.forward_tg);
                        refs.listener_tg_arns.extend(fwd);
                        refs.listener_unreadable |= bad;
                        let (types, bad) = collect_list_text(root, f.action_type.0, |action| {
                            text_field(action, f.action_type.1)
                        });
                        if types
                            .iter()
                            .any(|t| *t == "redirect" || *t == "fixed-response")
                            && let Some(arn) = text_field(root, f.lb_arn)
                        {
                            refs.lb_redirect_listeners.insert(arn);
                        }
                        refs.listener_unreadable |= bad;
                    }
                }
                TARGET_GROUP_KIND if complete(resource, ELBV2, "DescribeTargetGroups") => {
                    if let Some(f) = &target_groups {
                        let root = record.root();
                        let (arns, bad) = list_text_set(root, f.lb_arns);
                        refs.tg_lb_arns.extend(arns);
                        refs.tg_unreadable |= bad;
                    }
                }
                RULE_KIND if complete(resource, ELBV2, "DescribeRules") => {
                    if let Some(f) = &rules {
                        let root = record.root();
                        let (tgs, bad) =
                            collect_list_text_optional(root, f.action_tg.0, |action| {
                                present_text(action, f.action_tg.1)
                            });
                        refs.rule_tg_arns.extend(tgs);
                        refs.rule_unreadable |= bad;
                        let (fwd, bad) = forward_text_set(root, f.forward_tg);
                        refs.rule_tg_arns.extend(fwd);
                        refs.rule_unreadable |= bad;
                    }
                }
                NAT_KIND if complete(resource, EC2, "DescribeNatGateways") => {
                    if let Some(f) = &nat {
                        let root = record.root();
                        if let Some(id) = text_field(root, f.id) {
                            refs.nat_ids.insert(id);
                        }
                    }
                }
                ROUTE_TABLE_KIND if complete(resource, EC2, "DescribeRouteTables") => {
                    if let Some(f) = &route_tables {
                        let root = record.root();
                        let (n, bad) = collect_list_text_optional(root, f.nat_id.0, |route| {
                            present_text(route, f.nat_id.1)
                        });
                        refs.route_nat_ids.extend(n);
                        refs.route_nat_unreadable |= bad;
                        refs.route_unreadable |= bad;
                        let (g, bad) = collect_list_text_optional(root, f.gateway_id.0, |route| {
                            present_text(route, f.gateway_id.1)
                        });
                        refs.route_gateway_ids.extend(g);
                        refs.route_gateway_unreadable |= bad;
                        refs.route_unreadable |= bad;
                    }
                }
                TGW_ATTACHMENT_KIND
                    if complete(resource, EC2, "DescribeTransitGatewayAttachments") =>
                {
                    if let Some(f) = &tgw {
                        let root = record.root();
                        if let Some(id) = text_field(root, f.attach_tgw) {
                            if let Some(state) = text_field(root, f.attach_state) {
                                if (state == "available" || state == "attached")
                                    && !matches!(
                                        state,
                                        "deleted" | "deleting" | "failed" | "rejected"
                                    )
                                {
                                    refs.tgw_attach_ids.insert(id);
                                }
                            } else if field(root, f.attach_state).is_some() {
                                refs.tgw_unreadable = true;
                            }
                        } else if field(root, f.attach_tgw).is_some() {
                            refs.tgw_unreadable = true;
                        }
                    }
                }
                RESOLVER_RULE_KIND if complete(resource, RESOLVER, "ListResolverRules") => {
                    if let Some(f) = &resolver {
                        let root = record.root();
                        if let Some(id) = text_field(root, f.rule_ep_id) {
                            refs.resolver_rule_ep_ids.insert(id);
                        } else if field(root, f.rule_ep_id).is_some() {
                            refs.resolver_unreadable = true;
                        }
                    }
                }
                ASG_KIND if complete(resource, ASG, "DescribeAutoScalingGroups") => {
                    if let Some(f) = &asg {
                        let root = record.root();
                        let (arns, bad) = list_text_set(root, f.tg_arns);
                        refs.asg_tg_arns.extend(arns);
                        refs.asg_unreadable |= bad;
                    }
                }
                _ => {}
            }
        }
        Some(Self {
            lb,
            target_groups,
            nat,
            tgw,
            vpc_endpoint,
            resolver,
            scoped,
        })
    }
}

fn scope(resource: &ResourceKey) -> (&str, &str) {
    (resource.account.as_str(), resource.region.as_str())
}

fn refs_complete(
    context: &Context<'_>,
    resource: &ResourceKey,
    service: &str,
    operation: &str,
) -> bool {
    context.scope_complete(resource, service, operation)
}

fn incomplete_scope(refs: &Refs, ops: &[(&str, &str)]) -> bool {
    ops.iter()
        .any(|(svc, op)| refs.incomplete_ops.contains(&(*svc, *op)))
}

pub fn lb_empty_listeners(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.network else {
        return Disposition::NotAssessed("reviewed ELBv2 catalog schema");
    };
    let Some(lb) = &inv.lb else {
        return Disposition::NotAssessed("reviewed ELBv2 catalog schema");
    };
    if !refs_complete(context, resource, ELBV2, "DescribeLoadBalancers")
        || !refs_complete(context, resource, ELBV2, "DescribeListeners")
    {
        return Disposition::NotAssessed(
            "complete DescribeLoadBalancers and DescribeListeners scope for this load balancer's account and region",
        );
    }
    let Some(arn) = text_field(record.root(), lb.lb_arn) else {
        return Disposition::NotAssessed("LoadBalancerArn matching the inventory resource ID");
    };
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::Finding {
            reason: "load balancer with no listener in complete DescribeListeners scope; listener health and billed hour unknown",
            age_days: None,
            savings: None,
        };
    };
    if incomplete_scope(refs, &[(ELBV2, "DescribeListeners")]) {
        return Disposition::NotAssessed(
            "complete DescribeListeners scope for this load balancer's account and region",
        );
    }
    if refs.lb_unreadable {
        return Disposition::NotAssessed("readable LoadBalancerArn in DescribeListeners scope");
    }
    if refs.lb_listeners.contains(arn) {
        return Disposition::NoFinding;
    }
    Disposition::Finding {
        reason: "load balancer with no listener in complete DescribeListeners scope; listener health and billed hour unknown",
        age_days: None,
        savings: None,
    }
}

pub fn lb_no_targets(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.network else {
        return Disposition::NotAssessed("reviewed ELBv2 catalog schema");
    };
    let Some(lb) = &inv.lb else {
        return Disposition::NotAssessed("reviewed ELBv2 catalog schema");
    };
    if !refs_complete(context, resource, ELBV2, "DescribeLoadBalancers")
        || !refs_complete(context, resource, ELBV2, "DescribeTargetGroups")
        || !refs_complete(context, resource, ELBV2, "DescribeListeners")
        || !refs_complete(context, resource, ELBV2, "DescribeRules")
    {
        return Disposition::NotAssessed(
            "complete DescribeLoadBalancers, DescribeTargetGroups, DescribeListeners and DescribeRules scope for this load balancer's account and region",
        );
    }
    let Some(arn) = text_field(record.root(), lb.lb_arn) else {
        return Disposition::NotAssessed("LoadBalancerArn matching the inventory resource ID");
    };
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::Finding {
            reason: "load balancer with no target group in complete DescribeTargetGroups scope; target health and billed hour unknown",
            age_days: None,
            savings: None,
        };
    };
    if incomplete_scope(
        refs,
        &[
            (ELBV2, "DescribeTargetGroups"),
            (ELBV2, "DescribeListeners"),
            (ELBV2, "DescribeRules"),
        ],
    ) {
        return Disposition::NotAssessed(
            "complete DescribeTargetGroups, DescribeListeners and DescribeRules scope for this load balancer's account and region",
        );
    }
    if refs.tg_unreadable || refs.listener_unreadable || refs.rule_unreadable {
        return Disposition::NotAssessed("readable target group evidence in complete ELBv2 scope");
    }
    if refs.tg_lb_arns.contains(arn) || refs.lb_redirect_listeners.contains(arn) {
        return Disposition::NoFinding;
    }
    Disposition::Finding {
        reason: "load balancer with no target group in complete DescribeTargetGroups scope; target health and billed hour unknown",
        age_days: None,
        savings: None,
    }
}

pub fn nat_without_route_references(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.network else {
        return Disposition::NotAssessed("reviewed EC2 catalog schema");
    };
    let Some(nat) = &inv.nat else {
        return Disposition::NotAssessed("reviewed EC2 catalog schema");
    };
    if !refs_complete(context, resource, EC2, "DescribeNatGateways")
        || !refs_complete(context, resource, EC2, "DescribeRouteTables")
    {
        return Disposition::NotAssessed(
            "complete DescribeNatGateways and DescribeRouteTables scope for this NAT gateway's account and region",
        );
    }
    let Some(id) = text_field(record.root(), nat.id) else {
        return Disposition::NotAssessed("NatGatewayId matching the inventory resource ID");
    };
    let Some(state) = text_field(record.root(), nat.state) else {
        return Disposition::NotAssessed("State field present in text form");
    };
    if state == "deleted" || state == "deleting" || state == "failed" {
        return Disposition::NoFinding;
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::NotAssessed(
            "complete DescribeRouteTables scope for this NAT gateway's account and region",
        );
    };
    if incomplete_scope(refs, &[(EC2, "DescribeRouteTables")]) {
        return Disposition::NotAssessed(
            "complete DescribeRouteTables scope for this NAT gateway's account and region",
        );
    }
    if refs.route_nat_unreadable || refs.route_unreadable {
        return Disposition::NotAssessed("readable NatGatewayId in DescribeRouteTables scope");
    }
    if refs.route_nat_ids.contains(id) {
        return Disposition::NoFinding;
    }
    Disposition::Finding {
        reason: "NAT gateway with no route in complete DescribeRouteTables scope; 24-hour route coverage and billed hour unknown",
        age_days: None,
        savings: None,
    }
}

pub fn unattached_target_group(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.network else {
        return Disposition::NotAssessed("reviewed ELBv2 catalog schema");
    };
    let Some(tg) = &inv.target_groups else {
        return Disposition::NotAssessed("reviewed ELBv2 catalog schema");
    };
    if !refs_complete(context, resource, ELBV2, "DescribeTargetGroups")
        || !refs_complete(context, resource, ELBV2, "DescribeListeners")
        || !refs_complete(context, resource, ELBV2, "DescribeRules")
        || !refs_complete(context, resource, ASG, "DescribeAutoScalingGroups")
    {
        return Disposition::NotAssessed(
            "complete DescribeTargetGroups, DescribeListeners, DescribeRules and DescribeAutoScalingGroups scope for this target group's account and region",
        );
    }
    let Some(arn) = text_field(record.root(), tg.tg_arn) else {
        return Disposition::NotAssessed("TargetGroupArn matching the inventory resource ID");
    };
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::NotAssessed(
            "complete DescribeTargetGroups, DescribeListeners, DescribeRules and DescribeAutoScalingGroups scope for this target group's account and region",
        );
    };
    if incomplete_scope(
        refs,
        &[
            (ELBV2, "DescribeTargetGroups"),
            (ELBV2, "DescribeListeners"),
            (ELBV2, "DescribeRules"),
            (ASG, "DescribeAutoScalingGroups"),
        ],
    ) {
        return Disposition::NotAssessed(
            "complete DescribeTargetGroups, DescribeListeners, DescribeRules and DescribeAutoScalingGroups scope for this target group's account and region",
        );
    }
    if refs.tg_unreadable || refs.listener_unreadable || refs.rule_unreadable || refs.asg_unreadable
    {
        return Disposition::NotAssessed("readable target group evidence in complete scope");
    }
    let (own, bad) = list_text_set(record.root(), tg.lb_arns);
    if bad {
        return Disposition::NotAssessed("readable LoadBalancerArns in target group record");
    }
    if !own.is_empty() {
        return Disposition::NoFinding;
    }
    if refs.tg_lb_arns.contains(arn)
        || refs.listener_tg_arns.contains(arn)
        || refs.rule_tg_arns.contains(arn)
        || refs.asg_tg_arns.contains(arn)
    {
        return Disposition::NoFinding;
    }
    Disposition::Finding {
        reason: "target group with no listener, rule or Auto Scaling group reference in complete scope; listener and billed hour unknown",
        age_days: None,
        savings: None,
    }
}

pub fn empty_transit_gateway(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.network else {
        return Disposition::NotAssessed("reviewed EC2 catalog schema");
    };
    let Some(tgw) = &inv.tgw else {
        return Disposition::NotAssessed("reviewed EC2 catalog schema");
    };
    if !refs_complete(context, resource, EC2, "DescribeTransitGateways")
        || !refs_complete(context, resource, EC2, "DescribeTransitGatewayAttachments")
    {
        return Disposition::NotAssessed(
            "complete DescribeTransitGateways and DescribeTransitGatewayAttachments scope for this transit gateway's account and region",
        );
    }
    let Some(id) = text_field(record.root(), tgw.id) else {
        return Disposition::NotAssessed("TransitGatewayId matching the inventory resource ID");
    };
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::NotAssessed(
            "complete DescribeTransitGatewayAttachments scope for this transit gateway's account and region",
        );
    };
    if incomplete_scope(refs, &[(EC2, "DescribeTransitGatewayAttachments")]) {
        return Disposition::NotAssessed(
            "complete DescribeTransitGatewayAttachments scope for this transit gateway's account and region",
        );
    }
    if refs.tgw_unreadable {
        return Disposition::NotAssessed(
            "readable TransitGatewayId and State in DescribeTransitGatewayAttachments scope",
        );
    }
    if refs.tgw_attach_ids.contains(id) {
        return Disposition::NoFinding;
    }
    Disposition::Finding {
        reason: "transit gateway with no available attachment in complete DescribeTransitGatewayAttachments scope; attachment and billed hour unknown",
        age_days: None,
        savings: None,
    }
}

pub fn unreferenced_endpoint(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.network else {
        return Disposition::NotAssessed("reviewed EC2 catalog schema");
    };
    let Some(vpe) = &inv.vpc_endpoint else {
        return Disposition::NotAssessed("reviewed EC2 catalog schema");
    };
    if !refs_complete(context, resource, EC2, "DescribeVpcEndpoints")
        || !refs_complete(context, resource, EC2, "DescribeRouteTables")
    {
        return Disposition::NotAssessed(
            "complete DescribeVpcEndpoints and DescribeRouteTables scope for this endpoint's account and region",
        );
    }
    let Some(id) = text_field(record.root(), vpe.id) else {
        return Disposition::NotAssessed("VpcEndpointId matching the inventory resource ID");
    };
    let Some(kind) = text_field(record.root(), vpe.type_) else {
        return Disposition::NotAssessed("VpcEndpointType field present in text form");
    };
    if kind != "Gateway" {
        return Disposition::NotAssessed(
            "Gateway endpoint type; Interface and GatewayLoadBalancer endpoints are used through DNS or ENIs",
        );
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::NotAssessed(
            "complete DescribeRouteTables scope for this endpoint's account and region",
        );
    };
    if incomplete_scope(refs, &[(EC2, "DescribeRouteTables")]) {
        return Disposition::NotAssessed(
            "complete DescribeRouteTables scope for this endpoint's account and region",
        );
    }
    if refs.route_gateway_unreadable || refs.route_unreadable {
        return Disposition::NotAssessed("readable GatewayId in DescribeRouteTables scope");
    }
    if refs.route_gateway_ids.contains(id) {
        return Disposition::NoFinding;
    }
    Disposition::Finding {
        reason: "Gateway endpoint with no route in complete DescribeRouteTables scope; consumer and billed hour unknown",
        age_days: None,
        savings: None,
    }
}

pub fn unreferenced_resolver_endpoint(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.network else {
        return Disposition::NotAssessed("reviewed route53resolver catalog schema");
    };
    let Some(res) = &inv.resolver else {
        return Disposition::NotAssessed("reviewed route53resolver catalog schema");
    };
    if !refs_complete(context, resource, RESOLVER, "ListResolverEndpoints")
        || !refs_complete(context, resource, RESOLVER, "ListResolverRules")
    {
        return Disposition::NotAssessed(
            "complete ListResolverEndpoints and ListResolverRules scope for this resolver endpoint's account and region",
        );
    }
    let Some(id) = text_field(record.root(), res.ep_id) else {
        return Disposition::NotAssessed("ResolverEndpoint Id matching the inventory resource ID");
    };
    let Some(direction) = text_field(record.root(), res.direction) else {
        return Disposition::NotAssessed("Direction field present in text form");
    };
    if direction != "OUTBOUND" {
        return Disposition::NotAssessed("OUTBOUND direction; only OUTBOUND endpoints have rules");
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::NotAssessed(
            "complete ListResolverRules scope for this resolver endpoint's account and region",
        );
    };
    if incomplete_scope(refs, &[(RESOLVER, "ListResolverRules")]) {
        return Disposition::NotAssessed(
            "complete ListResolverRules scope for this resolver endpoint's account and region",
        );
    }
    if refs.resolver_unreadable {
        return Disposition::NotAssessed("readable ResolverEndpointId in ListResolverRules scope");
    }
    if refs.resolver_rule_ep_ids.contains(id) {
        return Disposition::NoFinding;
    }
    Disposition::Finding {
        reason: "OUTBOUND resolver endpoint with no rule in complete ListResolverRules scope; rule and billed hour unknown",
        age_days: None,
        savings: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::{
        inventory::{AccountId, Kind, Region, ResourceId},
        record::{Key, Value},
    };
    use std::collections::BTreeMap;

    fn catalog() -> RuntimeCatalog<'static> {
        RuntimeCatalog::from_bytes(include_bytes!("../../../../../catalog/aws-api.catalog"))
            .expect("catalog bytes")
    }

    fn record_with(id: FieldId, value: Value) -> Record {
        Record::encode(&Value::Map(BTreeMap::from([(Key::Field(id), value)])))
            .expect("record encodes")
    }

    fn record_two(a: FieldId, av: Value, b: FieldId, bv: Value) -> Record {
        Record::encode(&Value::Map(BTreeMap::from([
            (Key::Field(a), av),
            (Key::Field(b), bv),
        ])))
        .expect("record encodes")
    }

    fn key(kind: &str, id: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("123456789012").expect("account"),
            region: Region::parse("us-east-1").expect("region"),
            kind: Kind::parse(kind).expect("kind"),
            id: ResourceId::parse(id).expect("id"),
        }
    }

    fn eval<'a>(
        catalog: RuntimeCatalog<'a>,
        records: Vec<(ResourceKey, Record)>,
        complete: bool,
        f: fn(&Context<'_>, &ResourceKey, &Record) -> Disposition,
    ) -> Disposition {
        let ctx = Context::new(&catalog, &records, 0, |_, _, _| complete);
        f(&ctx, &ctx.records[0].0, &ctx.records[0].1)
    }

    fn nested_record(id: FieldId, value: Value) -> Record {
        Record::encode(&Value::Map(BTreeMap::from([(Key::Field(id), value)])))
            .expect("nested record encodes")
    }

    fn forward_listener_record(
        cat: &RuntimeCatalog<'static>,
        lb_arn: &str,
        tg_arn: &str,
    ) -> Record {
        let f = forward_field(
            cat,
            ELBV2,
            "DescribeListeners",
            "DefaultActions",
            "TargetGroups",
            "TargetGroupArn",
        )
        .expect("forward fields");
        let inner = Value::Map(BTreeMap::from([(
            Key::Field(f.member),
            Value::Text(tg_arn.into()),
        )]));
        let config = Value::Map(BTreeMap::from([(
            Key::Field(f.inner_list),
            Value::List(vec![inner]),
        )]));
        let outer = Value::Map(BTreeMap::from([(Key::Field(f.forward_config), config)]));
        let mut m = BTreeMap::new();
        m.insert(Key::Field(f.outer), Value::List(vec![outer]));
        let lb =
            item_field(cat, ELBV2, "DescribeListeners", "LoadBalancerArn").expect("listener arn");
        m.insert(Key::Field(lb), Value::Text(lb_arn.into()));
        Record::encode(&Value::Map(m)).expect("forward listener record encodes")
    }

    fn redirect_listener_record(cat: &RuntimeCatalog<'static>, lb_arn: &str) -> Record {
        let (list_id, ty) =
            list_pair_field(cat, ELBV2, "DescribeListeners", "DefaultActions", "Type")
                .expect("type pair");
        let action = Value::Map(BTreeMap::from([(
            Key::Field(ty),
            Value::Text("redirect".into()),
        )]));
        let mut m = BTreeMap::new();
        m.insert(Key::Field(list_id), Value::List(vec![action]));
        let lb =
            item_field(cat, ELBV2, "DescribeListeners", "LoadBalancerArn").expect("listener arn");
        m.insert(Key::Field(lb), Value::Text(lb_arn.into()));
        Record::encode(&Value::Map(m)).expect("redirect listener record encodes")
    }

    #[test]
    fn lb_empty_listeners_finding_healthy_and_missing() {
        let cat = catalog();
        let lb =
            item_field(&cat, ELBV2, "DescribeLoadBalancers", "LoadBalancerArn").expect("LB arn");
        let listener =
            item_field(&cat, ELBV2, "DescribeListeners", "LoadBalancerArn").expect("listener arn");
        let arn =
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/web/50dc6c495c0c9188";
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into())))],
                true,
                lb_empty_listeners
            ),
            Disposition::Finding { .. }
        ));
        assert_eq!(
            eval(
                cat.clone(),
                vec![
                    (key(LB_KIND, arn), record_with(lb, Value::Text(arn.into()))),
                    (
                        key(LISTENER_KIND, "listener-1"),
                        record_with(listener, Value::Text(arn.into()))
                    ),
                ],
                true,
                lb_empty_listeners
            ),
            Disposition::NoFinding
        );
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(key(LB_KIND, arn), record_with(lb, Value::Null))],
                true,
                lb_empty_listeners
            ),
            Disposition::NotAssessed(_)
        ));
        assert!(matches!(
            eval(
                cat,
                vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into())))],
                false,
                lb_empty_listeners
            ),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn lb_no_targets_finding_has_target_group_and_incomplete() {
        let cat = catalog();
        let lb =
            item_field(&cat, ELBV2, "DescribeLoadBalancers", "LoadBalancerArn").expect("LB arn");
        let tg =
            item_field(&cat, ELBV2, "DescribeTargetGroups", "LoadBalancerArns").expect("TG arns");
        let arn =
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/web/50dc6c495c0c9188";
        assert!(matches!(eval(cat.clone(), vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into()))), (key(TARGET_GROUP_KIND, "tg-1"), record_with(tg, Value::List(vec![Value::Text("arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/other/1111111111111111".into())])))], true, lb_no_targets), Disposition::Finding { .. }));
        assert_eq!(
            eval(
                cat.clone(),
                vec![
                    (key(LB_KIND, arn), record_with(lb, Value::Text(arn.into()))),
                    (
                        key(TARGET_GROUP_KIND, "tg-1"),
                        record_with(tg, Value::List(vec![Value::Text(arn.into())]))
                    )
                ],
                true,
                lb_no_targets
            ),
            Disposition::NoFinding
        );
        assert!(matches!(
            eval(
                cat,
                vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into())))],
                false,
                lb_no_targets
            ),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn nat_without_route_references_finding_healthy_deleted_and_incomplete() {
        let cat = catalog();
        let nat = item_field(&cat, EC2, "DescribeNatGateways", "NatGatewayId").expect("nat id");
        let state = item_field(&cat, EC2, "DescribeNatGateways", "State").expect("nat state");
        let (nat_list, nat_member) =
            list_pair_field(&cat, EC2, "DescribeRouteTables", "Routes", "NatGatewayId")
                .expect("nat pair");
        let id = "nat-01234567";
        let route_rec = nested_record(
            nat_list,
            Value::List(vec![Value::Map(BTreeMap::from([(
                Key::Field(nat_member),
                Value::Text("nat-07654321".into()),
            )]))]),
        );
        assert!(matches!(
            eval(
                cat.clone(),
                vec![
                    (
                        key(NAT_KIND, id),
                        record_two(
                            nat,
                            Value::Text(id.into()),
                            state,
                            Value::Text("available".into())
                        )
                    ),
                    (key(ROUTE_TABLE_KIND, "rtb-01234567"), route_rec)
                ],
                true,
                nat_without_route_references
            ),
            Disposition::Finding { .. }
        ));
        assert_eq!(
            eval(
                cat.clone(),
                vec![(
                    key(NAT_KIND, id),
                    record_two(
                        nat,
                        Value::Text(id.into()),
                        state,
                        Value::Text("deleted".into())
                    )
                )],
                true,
                nat_without_route_references
            ),
            Disposition::NoFinding
        );
        assert!(matches!(
            eval(
                cat,
                vec![(
                    key(NAT_KIND, id),
                    record_two(
                        nat,
                        Value::Text(id.into()),
                        state,
                        Value::Text("available".into())
                    )
                )],
                false,
                nat_without_route_references
            ),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn unattached_target_group_finding_healthy_and_incomplete() {
        let cat = catalog();
        let tg = item_field(&cat, ELBV2, "DescribeTargetGroups", "TargetGroupArn").expect("TG arn");
        let arn =
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/web/50dc6c495c0c9188";
        assert!(matches!(eval(cat.clone(), vec![(key(TARGET_GROUP_KIND, arn), record_with(tg, Value::Text(arn.into()))), (key(TARGET_GROUP_KIND, "tg-2"), record_with(tg, Value::Text("arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/web/1111111111111111".into())))], true, unattached_target_group), Disposition::Finding { .. }));
        let (action_list, action_member) = list_pair_field(
            &cat,
            ELBV2,
            "DescribeListeners",
            "DefaultActions",
            "TargetGroupArn",
        )
        .expect("action pair");
        assert_eq!(
            eval(
                cat.clone(),
                vec![
                    (
                        key(TARGET_GROUP_KIND, arn),
                        record_with(tg, Value::Text(arn.into()))
                    ),
                    (
                        key(LISTENER_KIND, "listener-1"),
                        nested_record(
                            action_list,
                            Value::List(vec![Value::Map(BTreeMap::from([(
                                Key::Field(action_member),
                                Value::Text(arn.into())
                            )]))])
                        )
                    )
                ],
                true,
                unattached_target_group
            ),
            Disposition::NoFinding
        );
        assert!(matches!(
            eval(
                cat,
                vec![(
                    key(TARGET_GROUP_KIND, arn),
                    record_with(tg, Value::Text(arn.into()))
                )],
                false,
                unattached_target_group
            ),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn empty_transit_gateway_finding_healthy_and_incomplete() {
        let cat = catalog();
        let tgw =
            item_field(&cat, EC2, "DescribeTransitGateways", "TransitGatewayId").expect("tgw id");
        let id = "tgw-01234567";
        assert!(matches!(
            eval(
                cat.clone(),
                vec![
                    (key(TGW_KIND, id), record_with(tgw, Value::Text(id.into()))),
                    (
                        key(TGW_ATTACHMENT_KIND, "tgw-attach-1"),
                        record_with(tgw, Value::Text("tgw-07654321".into()))
                    )
                ],
                true,
                empty_transit_gateway
            ),
            Disposition::Finding { .. }
        ));
        let attach_tgw = item_field(
            &cat,
            EC2,
            "DescribeTransitGatewayAttachments",
            "TransitGatewayId",
        )
        .expect("attach tgw");
        let attach_state = item_field(&cat, EC2, "DescribeTransitGatewayAttachments", "State")
            .expect("attach state");
        assert_eq!(
            eval(
                cat.clone(),
                vec![
                    (key(TGW_KIND, id), record_with(tgw, Value::Text(id.into()))),
                    (
                        key(TGW_ATTACHMENT_KIND, "tgw-attach-1"),
                        record_two(
                            attach_tgw,
                            Value::Text(id.into()),
                            attach_state,
                            Value::Text("available".into())
                        )
                    )
                ],
                true,
                empty_transit_gateway
            ),
            Disposition::NoFinding
        );
        assert!(matches!(
            eval(
                cat,
                vec![(key(TGW_KIND, id), record_with(tgw, Value::Text(id.into())))],
                false,
                empty_transit_gateway
            ),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn unreferenced_endpoint_finding_healthy_interface_and_incomplete() {
        let cat = catalog();
        let ep =
            item_field(&cat, EC2, "DescribeVpcEndpoints", "VpcEndpointId").expect("endpoint id");
        let kind = item_field(&cat, EC2, "DescribeVpcEndpoints", "VpcEndpointType")
            .expect("endpoint type");
        let id = "vpce-01234567";
        assert!(matches!(
            eval(
                cat.clone(),
                vec![
                    (
                        key(VPC_ENDPOINT_KIND, id),
                        record_two(
                            ep,
                            Value::Text(id.into()),
                            kind,
                            Value::Text("Gateway".into())
                        )
                    ),
                    (
                        key(ROUTE_TABLE_KIND, "rtb-01234567"),
                        record_with(ep, Value::Text("vpce-07654321".into()))
                    )
                ],
                true,
                unreferenced_endpoint
            ),
            Disposition::Finding { .. }
        ));
        let (gw_list, gw_member) =
            list_pair_field(&cat, EC2, "DescribeRouteTables", "Routes", "GatewayId")
                .expect("gw pair");
        assert_eq!(
            eval(
                cat.clone(),
                vec![
                    (
                        key(VPC_ENDPOINT_KIND, id),
                        record_two(
                            ep,
                            Value::Text(id.into()),
                            kind,
                            Value::Text("Gateway".into())
                        )
                    ),
                    (
                        key(ROUTE_TABLE_KIND, "rtb-01234567"),
                        nested_record(
                            gw_list,
                            Value::List(vec![Value::Map(BTreeMap::from([(
                                Key::Field(gw_member),
                                Value::Text(id.into())
                            )]))])
                        )
                    )
                ],
                true,
                unreferenced_endpoint
            ),
            Disposition::NoFinding
        );
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(
                    key(VPC_ENDPOINT_KIND, id),
                    record_two(
                        ep,
                        Value::Text(id.into()),
                        kind,
                        Value::Text("Interface".into())
                    )
                )],
                true,
                unreferenced_endpoint
            ),
            Disposition::NotAssessed(_)
        ));
        assert!(matches!(
            eval(
                cat,
                vec![(
                    key(VPC_ENDPOINT_KIND, id),
                    record_two(
                        ep,
                        Value::Text(id.into()),
                        kind,
                        Value::Text("Gateway".into())
                    )
                )],
                false,
                unreferenced_endpoint
            ),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn weighted_forward_only_makes_target_group_attached() {
        let cat = catalog();
        let tg = item_field(&cat, ELBV2, "DescribeTargetGroups", "TargetGroupArn").expect("TG arn");
        let arn =
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/web/50dc6c495c0c9188";
        let lb_arn =
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/web/50dc6c495c0c9188";
        let ctx_records = vec![
            (
                key(TARGET_GROUP_KIND, arn),
                record_with(tg, Value::Text(arn.into())),
            ),
            (
                key(LISTENER_KIND, "listener-1"),
                forward_listener_record(&cat, lb_arn, arn),
            ),
        ];
        assert_eq!(
            eval(cat, ctx_records, true, unattached_target_group),
            Disposition::NoFinding
        );
    }

    #[test]
    fn redirect_only_makes_lb_have_targets() {
        let cat = catalog();
        let lb =
            item_field(&cat, ELBV2, "DescribeLoadBalancers", "LoadBalancerArn").expect("LB arn");
        let arn =
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/web/50dc6c495c0c9188";
        let ctx_records = vec![
            (key(LB_KIND, arn), record_with(lb, Value::Text(arn.into()))),
            (
                key(LISTENER_KIND, "listener-1"),
                redirect_listener_record(&cat, arn),
            ),
        ];
        assert_eq!(
            eval(cat, ctx_records, true, lb_no_targets),
            Disposition::NoFinding
        );
    }

    #[test]
    fn route_table_mixing_nat_and_gateway_routes() {
        let cat = catalog();
        let nat = item_field(&cat, EC2, "DescribeNatGateways", "NatGatewayId").expect("nat id");
        let state = item_field(&cat, EC2, "DescribeNatGateways", "State").expect("nat state");
        let (nat_list, nat_member) =
            list_pair_field(&cat, EC2, "DescribeRouteTables", "Routes", "NatGatewayId")
                .expect("nat pair");
        let (gw_list, gw_member) =
            list_pair_field(&cat, EC2, "DescribeRouteTables", "Routes", "GatewayId")
                .expect("gw pair");
        let nat_route = Value::Map(BTreeMap::from([(
            Key::Field(nat_member),
            Value::Text("nat-01234567".into()),
        )]));
        let gw_route = Value::Map(BTreeMap::from([(
            Key::Field(gw_member),
            Value::Text("igw-01234567".into()),
        )]));
        let routes = Value::List(vec![nat_route, gw_route]);
        let id = "nat-01234567";
        let ctx_records = vec![
            (
                key(NAT_KIND, id),
                record_two(
                    nat,
                    Value::Text(id.into()),
                    state,
                    Value::Text("available".into()),
                ),
            ),
            (
                key(ROUTE_TABLE_KIND, "rtb-01234567"),
                nested_record(nat_list, routes),
            ),
        ];
        assert_eq!(
            eval(cat, ctx_records, true, nat_without_route_references),
            Disposition::NoFinding
        );
    }

    #[test]
    fn unreadable_load_balancer_arn_gives_not_assessed() {
        let cat = catalog();
        let lb =
            item_field(&cat, ELBV2, "DescribeLoadBalancers", "LoadBalancerArn").expect("LB arn");
        let listener =
            item_field(&cat, ELBV2, "DescribeListeners", "LoadBalancerArn").expect("listener arn");
        let arn =
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/web/50dc6c495c0c9188";
        let ctx_records = vec![
            (key(LB_KIND, arn), record_with(lb, Value::Text(arn.into()))),
            (
                key(LISTENER_KIND, "listener-1"),
                record_with(listener, Value::Bool(true)),
            ),
        ];
        assert!(matches!(
            eval(cat, ctx_records, true, lb_empty_listeners),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn incomplete_listener_listing_gives_not_assessed() {
        let cat = catalog();
        let lb =
            item_field(&cat, ELBV2, "DescribeLoadBalancers", "LoadBalancerArn").expect("LB arn");
        let arn =
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/web/50dc6c495c0c9188";
        assert!(matches!(
            eval(
                cat,
                vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into())))],
                false,
                lb_empty_listeners
            ),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn unreferenced_resolver_endpoint_finding_healthy_inbound_and_incomplete() {
        let cat = catalog();
        let ep = item_field(&cat, RESOLVER, "ListResolverEndpoints", "Id").expect("endpoint id");
        let direction =
            item_field(&cat, RESOLVER, "ListResolverEndpoints", "Direction").expect("direction");
        let id = "re-01234567";
        assert!(matches!(
            eval(
                cat.clone(),
                vec![
                    (
                        key(RESOLVER_ENDPOINT_KIND, id),
                        record_two(
                            ep,
                            Value::Text(id.into()),
                            direction,
                            Value::Text("OUTBOUND".into())
                        )
                    ),
                    (
                        key(RESOLVER_RULE_KIND, "rule-1"),
                        record_with(ep, Value::Text("re-07654321".into()))
                    )
                ],
                true,
                unreferenced_resolver_endpoint
            ),
            Disposition::Finding { .. }
        ));
        let rule_ep =
            item_field(&cat, RESOLVER, "ListResolverRules", "ResolverEndpointId").expect("rule ep");
        assert_eq!(
            eval(
                cat.clone(),
                vec![
                    (
                        key(RESOLVER_ENDPOINT_KIND, id),
                        record_two(
                            ep,
                            Value::Text(id.into()),
                            direction,
                            Value::Text("OUTBOUND".into())
                        )
                    ),
                    (
                        key(RESOLVER_RULE_KIND, "rule-1"),
                        record_with(rule_ep, Value::Text(id.into()))
                    )
                ],
                true,
                unreferenced_resolver_endpoint
            ),
            Disposition::NoFinding
        );
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(
                    key(RESOLVER_ENDPOINT_KIND, id),
                    record_two(
                        ep,
                        Value::Text(id.into()),
                        direction,
                        Value::Text("INBOUND".into())
                    )
                )],
                true,
                unreferenced_resolver_endpoint
            ),
            Disposition::NotAssessed(_)
        ));
        assert!(matches!(
            eval(
                cat,
                vec![(
                    key(RESOLVER_ENDPOINT_KIND, id),
                    record_two(
                        ep,
                        Value::Text(id.into()),
                        direction,
                        Value::Text("OUTBOUND".into())
                    )
                )],
                false,
                unreferenced_resolver_endpoint
            ),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn incomplete_reference_scope_not_assessed() {
        let cat = catalog();
        // lb_empty_listeners: only a listener record, incomplete scope
        let lb = item_field(&cat, ELBV2, "DescribeLoadBalancers", "LoadBalancerArn").unwrap();
        let arn = "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/web/1111111111111111";
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into())))],
                false,
                lb_empty_listeners
            ),
            Disposition::NotAssessed(_)
        ));
        // lb_no_targets: target group record, incomplete scope
        let tg = item_field(&cat, ELBV2, "DescribeTargetGroups", "LoadBalancerArns").unwrap();
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(
                    key(TARGET_GROUP_KIND, "tg-1"),
                    record_with(tg, Value::List(vec![Value::Text(arn.into())]))
                )],
                false,
                lb_no_targets
            ),
            Disposition::NotAssessed(_)
        ));
        // nat_without_route_references: route table record, incomplete scope
        let (nat, state) = (
            item_field(&cat, EC2, "DescribeNatGateways", "NatGatewayId").unwrap(),
            item_field(&cat, EC2, "DescribeNatGateways", "State").unwrap(),
        );
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(
                    key(NAT_KIND, "nat-01234567"),
                    record_two(
                        nat,
                        Value::Text("nat-01234567".into()),
                        state,
                        Value::Text("available".into())
                    )
                )],
                false,
                nat_without_route_references
            ),
            Disposition::NotAssessed(_)
        ));
        // unattached_target_group: listener record, incomplete scope
        let tg_arn = item_field(&cat, ELBV2, "DescribeTargetGroups", "TargetGroupArn").unwrap();
        assert!(matches!(eval(cat.clone(), vec![(key(TARGET_GROUP_KIND, "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/web/1111111111111111"), record_with(tg_arn, Value::Text("arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/web/1111111111111111".into())))], false, unattached_target_group), Disposition::NotAssessed(_)));
        // empty_transit_gateway: attachment record, incomplete scope
        let attach = item_field(
            &cat,
            EC2,
            "DescribeTransitGatewayAttachments",
            "TransitGatewayId",
        )
        .unwrap();
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(
                    key(TGW_ATTACHMENT_KIND, "tgw-attach-1"),
                    record_with(attach, Value::Text("tgw-07654321".into()))
                )],
                false,
                empty_transit_gateway
            ),
            Disposition::NotAssessed(_)
        ));
        // unreferenced_endpoint: route table record, incomplete scope
        let ep = item_field(&cat, EC2, "DescribeVpcEndpoints", "VpcEndpointId").unwrap();
        assert!(matches!(
            eval(
                cat.clone(),
                vec![(
                    key(VPC_ENDPOINT_KIND, "vpce-07654321"),
                    record_with(ep, Value::Text("vpce-07654321".into()))
                )],
                false,
                unreferenced_endpoint
            ),
            Disposition::NotAssessed(_)
        ));
        // unreferenced_resolver_endpoint: resolver rule record, incomplete scope
        let rule_ep =
            item_field(&cat, RESOLVER, "ListResolverRules", "ResolverEndpointId").unwrap();
        assert!(matches!(
            eval(
                cat,
                vec![(
                    key(RESOLVER_RULE_KIND, "res-01234567"),
                    record_with(rule_ep, Value::Text("res-01234567".into()))
                )],
                false,
                unreferenced_resolver_endpoint
            ),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn empty_listener_scope_idle_lb_is_finding() {
        let cat = catalog();
        let lb = item_field(&cat, ELBV2, "DescribeLoadBalancers", "LoadBalancerArn").unwrap();
        let arn = "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/web/1111111111111111";
        assert!(matches!(
            eval(
                cat,
                vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into())))],
                true,
                lb_empty_listeners
            ),
            Disposition::Finding { .. }
        ));
    }

    #[test]
    fn tgw_deleted_attachment_does_not_count() {
        let cat = catalog();
        let tgw = item_field(&cat, EC2, "DescribeTransitGateways", "TransitGatewayId").unwrap();
        let attach = item_field(
            &cat,
            EC2,
            "DescribeTransitGatewayAttachments",
            "TransitGatewayId",
        )
        .unwrap();
        let state = item_field(&cat, EC2, "DescribeTransitGatewayAttachments", "State").unwrap();
        let id = "tgw-07654321";
        assert!(matches!(
            eval(
                cat,
                vec![
                    (key(TGW_KIND, id), record_with(tgw, Value::Text(id.into()))),
                    (
                        key(TGW_ATTACHMENT_KIND, "tgw-attach-1"),
                        record_two(
                            attach,
                            Value::Text(id.into()),
                            state,
                            Value::Text("deleted".into())
                        )
                    )
                ],
                true,
                empty_transit_gateway
            ),
            Disposition::Finding { .. }
        ));
    }
}
