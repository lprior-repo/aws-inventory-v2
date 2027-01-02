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

const LB_KIND: &str = "AWS::ElasticLoadBalancingV2::LoadBalancer";
const LISTENER_KIND: &str = "AWS::ElasticLoadBalancingV2::Listener";
const TARGET_GROUP_KIND: &str = "AWS::ElasticLoadBalancingV2::TargetGroup";
const RULE_KIND: &str = "AWS::ElasticLoadBalancingV2::Rule";
const ROUTE_TABLE_KIND: &str = "AWS::EC2::RouteTable";
const NAT_KIND: &str = "AWS::EC2::NatGateway";
const TGW_KIND: &str = "AWS::EC2::TransitGateway";
const TGW_ATTACHMENT_KIND: &str = "AWS::EC2::TransitGatewayAttachment";
const VPC_ENDPOINT_KIND: &str = "AWS::EC2::VpcEndpoint";
const RESOLVER_ENDPOINT_KIND: &str = "AWS::Route53Resolver::ResolverEndpoint";
const RESOLVER_RULE_KIND: &str = "AWS::Route53Resolver::ResolverRule";
const ASG_KIND: &str = "AWS::AutoScaling::AutoScalingGroup";

fn item_field(catalog: &RuntimeCatalog<'_>, service: &str, operation: &str, name: &str) -> Option<FieldId> {
    let plan = catalog.lookup(service, operation)?;
    let emission = plan.resource_emissions().primary();
    let item = item_shape(plan, emission)?;
    let svc = plan.service();
    member(&svc, item, name).map(|m| m.id)
}

fn list_pair_field(catalog: &RuntimeCatalog<'_>, service: &str, operation: &str, list_name: &str, member_name: &str) -> Option<(FieldId, FieldId)> {
    let plan = catalog.lookup(service, operation)?;
    let emission = plan.resource_emissions().primary();
    let item = item_shape(plan, emission)?;
    let svc = plan.service();
    let list_member = member(&svc, item, list_name)?;
    let Target::Shape(list_shape) = list_member.target else { return None };
    let element = svc.shape(list_shape).ok()??.element().ok()??;
    member(&svc, element, member_name).map(|m| (list_member.id, m.id))
}

#[derive(Clone, Copy)]
struct ForwardFields { outer: FieldId, inner_list: FieldId, member: FieldId }

fn forward_field(catalog: &RuntimeCatalog<'_>, service: &str, operation: &str, outer_list: &str, inner_list: &str, member_name: &str) -> Option<ForwardFields> {
    let plan = catalog.lookup(service, operation)?;
    let emission = plan.resource_emissions().primary();
    let item = item_shape(plan, emission)?;
    let svc = plan.service();
    let outer = member(&svc, item, outer_list)?;
    let Target::Shape(outer_shape) = outer.target else { return None };
    let element = svc.shape(outer_shape).ok()??.element().ok()??;
    let inner = member(&svc, element, "ForwardConfig")?;
    let Target::Shape(inner_shape) = inner.target else { return None };
    let inner_list_member = member(&svc, inner_shape, inner_list)?;
    let Target::Shape(inner_list_shape) = inner_list_member.target else { return None };
    let inner_element = svc.shape(inner_list_shape).ok()??.element().ok()??;
    member(&svc, inner_element, member_name).map(|m| ForwardFields { outer: outer.id, inner_list: inner_list_member.id, member: m.id })
}

fn text_field<'a>(root: MapRef<'a>, id: FieldId) -> Option<&'a str> {
    match field(root, id) { Some(ValueRef::Text(t)) => Some(t), _ => None }
}

fn list_text_set<'a>(root: MapRef<'a>, id: FieldId) -> (BTreeSet<&'a str>, bool, bool) {
    let mut out = BTreeSet::new(); let mut bad = false; let mut present = false;
    match field(root, id) {
        Some(ValueRef::List(list)) => { present = true; for e in list.try_iter().unwrap_or_default() { match e.as_ref().and_then(|v| Some(v)) { Some(ValueRef::Text(t)) => { out.insert(t); } _ => bad = true } } }
        Some(_) => { present = true; bad = true; }
        None => {}
    }
    (out, bad, present)
}

fn list_map_text_set<'a>(root: MapRef<'a>, list_id: FieldId, member_id: FieldId) -> (BTreeSet<&'a str>, bool, bool) {
    let mut out = BTreeSet::new(); let mut bad = false; let mut present = false;
    match field(root, list_id) {
        Some(ValueRef::List(list)) => { present = true; for e in list.try_iter().unwrap_or_default() { match e.as_ref().and_then(|v| Some(v)) { Some(ValueRef::Map(map)) => match text_field(map, member_id) { Some(t) => { out.insert(t); } None => bad = true }, _ => bad = true } } }
        Some(_) => { present = true; bad = true; }
        None => {}
    }
    (out, bad, present)
}

fn list_map_text_set_opt<'a>(root: MapRef<'a>, list_id: FieldId, member_id: FieldId) -> (BTreeSet<&'a str>, bool, bool) {
    let mut out = BTreeSet::new(); let mut bad = false; let mut present = false;
    match field(root, list_id) {
        Some(ValueRef::List(list)) => { present = true; for e in list.try_iter().unwrap_or_default() { match e.as_ref().and_then(|v| Some(v)) { Some(ValueRef::Map(map)) => match field(map, member_id) { None => {} Some(ValueRef::Text(t)) => { out.insert(t); } _ => bad = true }, _ => bad = true } } }
        Some(_) => { present = true; bad = true; }
        None => {}
    }
    (out, bad, present)
}

fn forward_text_set<'a>(root: MapRef<'a>, f: ForwardFields) -> (BTreeSet<&'a str>, bool, bool) {
    let mut out = BTreeSet::new(); let mut bad = false; let mut present = false;
    match field(root, f.outer) {
        Some(ValueRef::List(list)) => { present = true; for e in list.try_iter().unwrap_or_default() { match e.as_ref().and_then(|v| Some(v)) { Some(ValueRef::Map(map)) => { let (s, b, p) = list_map_text_set(map, f.inner_list, f.member); out.extend(s); bad |= b; present |= p; } _ => bad = true } } }
        Some(_) => { present = true; bad = true; }
        None => {}
    }
    (out, bad, present)
}

pub(super) struct Inventory<'a> {
    lb: Option<LBFields>, listeners: Option<ListenerFields>, target_groups: Option<TGFields>,
    rules: Option<RuleFields>, nat: Option<NatFields>, route_tables: Option<RouteFields>,
    tgw: Option<TGWFields>, vpc_endpoint: Option<VPEFields>, resolver: Option<ResolverFields>,
    asg: Option<ASGFields>, scoped: BTreeMap<(&'a str, &'a str), Refs<'a>>,
}

struct LBFields { lb_arn: FieldId }
struct ListenerFields { lb_arn: FieldId, action_tg: (FieldId, FieldId), forward_tg: ForwardFields }
struct TGFields { lb_arens: FieldId, tg_arn: FieldId }
struct RuleFields { action_tg: (FieldId, FieldId), forward_tg: ForwardFields }
struct NatFields { id: FieldId, state: FieldId }
struct RouteFields { nat_id: (FieldId, FieldId), gateway_id: (FieldId, FieldId) }
struct TGWFields { id: FieldId, attach_tgw: FieldId }
struct VPEFields { id: FieldId, type_: FieldId }
struct ResolverFields { ep_id: FieldId, direction: FieldId, rule_ep_id: FieldId }
struct ASGFields { tg_arens: FieldId }

#[derive(Default)]
struct Refs<'a> {
    lb_listeners: BTreeSet<&'a str>, lb_present: bool,
    tg_lb_arens: BTreeSet<&'a str>, tg_present: bool,
    listener_tg_arens: BTreeSet<&'a str>, listener_present: bool,
    rule_tg_arens: BTreeSet<&'a str>, rule_present: bool,
    nat_ids: BTreeSet<&'a str>, nat_present: bool,
    route_nat_ids: BTreeSet<&'a str>, route_gateway_ids: BTreeSet<&'a str>, route_present: bool,
    tgw_attach_ids: BTreeSet<&'a str>, tgw_present: bool,
    resolver_rule_ep_ids: BTreeSet<&'a str>, resolver_present: bool,
    asg_tg_arens: BTreeSet<&'a str>, asg_present: bool,
    unreadable: bool,
}

impl<'a> Inventory<'a> {
    pub(super) fn build(catalog: &'a RuntimeCatalog<'a>, records: &'a [(ResourceKey, Record)], complete: impl Fn(&ResourceKey, &str, &str) -> bool) -> Option<Self> {
        let lb = item_field(catalog, ELBV2, "DescribeLoadBalancers", "LoadBalancerArn").map(|lb_arn| LBFields { lb_arn })?;
        let listeners = item_field(catalog, ELBV2, "DescribeListeners", "LoadBalancerArn").and_then(|lb_arn| {
            list_pair_field(catalog, ELBV2, "DescribeListeners", "DefaultActions", "TargetGroupArn").and_then(|action_tg| {
                forward_field(catalog, ELBV2, "DescribeListeners", "DefaultActions", "TargetGroups", "TargetGroupArn").map(|forward_tg| ListenerFields { lb_arn, action_tg, forward_tg })
            })
        })?;
        let target_groups = item_field(catalog, ELBV2, "DescribeTargetGroups", "LoadBalancerArns").and_then(|lb_arens| item_field(catalog, ELBV2, "DescribeTargetGroups", "TargetGroupArn").map(|tg_arn| TGFields { lb_arens, tg_arn }))?;
        let rules = list_pair_field(catalog, ELBV2, "DescribeRules", "Actions", "TargetGroupArn").and_then(|action_tg| forward_field(catalog, ELBV2, "DescribeRules", "Actions", "TargetGroups", "TargetGroupArn").map(|forward_tg| RuleFields { action_tg, forward_tg }))?;
        let nat = item_field(catalog, EC2, "DescribeNatGateways", "NatGatewayId").and_then(|id| item_field(catalog, EC2, "DescribeNatGateways", "State").map(|state| NatFields { id, state }))?;
        let route_tables = list_pair_field(catalog, EC2, "DescribeRouteTables", "Routes", "NatGatewayId").and_then(|nat_id| list_pair_field(catalog, EC2, "DescribeRouteTables", "Routes", "GatewayId").map(|gateway_id| RouteFields { nat_id, gateway_id }))?;
        let tgw = item_field(catalog, EC2, "DescribeTransitGateways", "TransitGatewayId").and_then(|id| item_field(catalog, EC2, "DescribeTransitGatewayAttachments", "TransitGatewayId").map(|attach_tgw| TGWFields { id, attach_tgw }))?;
        let vpc_endpoint = item_field(catalog, EC2, "DescribeVpcEndpoints", "VpcEndpointId").and_then(|id| item_field(catalog, EC2, "DescribeVpcEndpoints", "VpcEndpointType").map(|type_| VPEFields { id, type_ }))?;
        let resolver = item_field(catalog, RESOLVER, "ListResolverEndpoints", "Id").and_then(|ep_id| item_field(catalog, RESOLVER, "ListResolverEndpoints", "Direction").and_then(|direction| item_field(catalog, RESOLVER, "ListResolverRules", "ResolverEndpointId").map(|rule_ep_id| ResolverFields { ep_id, direction, rule_ep_id })))?;
        let asg = item_field(catalog, ASG, "DescribeAutoScalingGroups", "TargetGroupARNs").map(|tg_arens| ASGFields { tg_arens })?;
        let mut scoped: BTreeMap<(&str, &str), Refs> = BTreeMap::new();
        for (resource, record) in records {
            let refs = scoped.entry(scope(resource)).or_default();
            match resource.kind.as_str() {
                LISTENER_KIND if complete(resource, ELBV2, "DescribeListeners") => {
                    if let Some(f) = &listeners { let root = record.root(); if let Some(arn) = text_field(root, f.lb_arn) { refs.lb_listeners.insert(arn); refs.lb_present = true; } let (tgs, bad, p) = list_map_text_set(root, f.action_tg.0, f.action_tg.1); refs.listener_tg_arens.extend(tgs); refs.unreadable |= bad; refs.listener_present |= p; let (fwd, bad, p) = forward_text_set(root, f.forward_tg); refs.listener_tg_arens.extend(fwd); refs.unreadable |= bad; refs.listener_present |= p; }
                }
                TARGET_GROUP_KIND if complete(resource, ELBV2, "DescribeTargetGroups") => {
                    if let Some(f) = &target_groups { let root = record.root(); let (arens, bad, p) = list_text_set(root, f.lb_arens); refs.tg_lb_arens.extend(arens); refs.unreadable |= bad; refs.tg_present |= p; }
                }
                RULE_KIND if complete(resource, ELBV2, "DescribeRules") => {
                    if let Some(f) = &rules { let root = record.root(); let (tgs, bad, p) = list_map_text_set(root, f.action_tg.0, f.action_tg.1); refs.rule_tg_arens.extend(tgs); refs.unreadable |= bad; refs.rule_present |= p; let (fwd, bad, p) = forward_text_set(root, f.forward_tg); refs.rule_tg_arens.extend(fwd); refs.unreadable |= bad; refs.rule_present |= p; }
                }
                NAT_KIND if complete(resource, EC2, "DescribeNatGateways") => {
                    if let Some(f) = &nat { let root = record.root(); if let Some(id) = text_field(root, f.id) { refs.nat_ids.insert(id); refs.nat_present = true; } }
                }
                ROUTE_TABLE_KIND if complete(resource, EC2, "DescribeRouteTables") => {
                    if let Some(f) = &route_tables { let root = record.root(); let (n, bad, p) = list_map_text_set_opt(root, f.nat_id.0, f.nat_id.1); refs.route_nat_ids.extend(n); refs.unreadable |= bad; refs.route_present |= p; let (g, bad, p) = list_map_text_set_opt(root, f.gateway_id.0, f.gateway_id.1); refs.route_gateway_ids.extend(g); refs.unreadable |= bad; refs.route_present |= p; }
                }
                TGW_ATTACHMENT_KIND if complete(resource, EC2, "DescribeTransitGatewayAttachments") => {
                    if let Some(f) = &tgw { let root = record.root(); if let Some(id) = text_field(root, f.attach_tgw) { refs.tgw_attach_ids.insert(id); refs.tgw_present = true; } }
                }
                RESOLVER_RULE_KIND if complete(resource, RESOLVER, "ListResolverRules") => {
                    if let Some(f) = &resolver { let root = record.root(); if let Some(id) = text_field(root, f.rule_ep_id) { refs.resolver_rule_ep_ids.insert(id); refs.resolver_present = true; } }
                }
                ASG_KIND if complete(resource, ASG, "DescribeAutoScalingGroups") => {
                    if let Some(f) = &asg { let root = record.root(); let (arens, bad, p) = list_text_set(root, f.tg_arens); refs.asg_tg_arens.extend(arens); refs.unreadable |= bad; refs.asg_present |= p; }
                }
                _ => (),
            }
        }
        Some(Self { lb, listeners, target_groups, rules, nat, route_tables, tgw, vpc_endpoint, resolver, asg, scoped })
    }
}

fn scope<'a>(resource: &'a ResourceKey) -> (&'a str, &'a str) { (resource.account.as_str(), resource.region.as_str()) }
fn refs_complete(context: &Context<'_>, resource: &ResourceKey, service: &str, operation: &str) -> bool { context.scope_complete(resource, service, operation) }

pub fn lb_empty_listeners(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.network else { return Disposition::NotAssessed("reviewed ELBv2 catalog schema"); };
    let Some(lb) = &inv.lb else { return Disposition::NotAssessed("reviewed ELBv2 catalog schema"); };
    if !refs_complete(context, resource, ELBV2, "DescribeLoadBalancers") || !refs_complete(context, resource, ELBV2, "DescribeListeners") { return Disposition::NotAssessed("complete DescribeLoadBalancers and DescribeListeners scope for this load balancer's account and region"); }
    let Some(arn) = text_field(record.root(), lb.lb_arn) else { return Disposition::NotAssessed("LoadBalancerArn matching the inventory resource ID"); };
    match inv.scoped.get(&scope(resource)) {
        Some(refs) if refs.lb_present && !refs.unreadable && refs.lb_listeners.contains(arn) => Disposition::NoFinding,
        Some(refs) if refs.lb_present && !refs.unreadable => Disposition::Finding { reason: "load balancer with no listener in complete DescribeListeners scope; listener health and billed hour unknown", age_days: None, savings: None },
        _ => Disposition::NotAssessed("complete DescribeListeners scope for this load balancer's account and region"),
    }
}

pub fn lb_no_targets(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.network else { return Disposition::NotAssessed("reviewed ELBv2 catalog schema"); };
    let Some(lb) = &inv.lb else { return Disposition::NotAssessed("reviewed ELBv2 catalog schema"); };
    if !refs_complete(context, resource, ELBV2, "DescribeLoadBalancers") || !refs_complete(context, resource, ELBV2, "DescribeTargetGroups") || !refs_complete(context, resource, ELBV2, "DescribeListeners") || !refs_complete(context, resource, ELBV2, "DescribeRules") { return Disposition::NotAssessed("complete DescribeLoadBalancers, DescribeTargetGroups, DescribeListeners and DescribeRules scope for this load balancer's account and region"); }
    let Some(arn) = text_field(record.root(), lb.lb_arn) else { return Disposition::NotAssessed("LoadBalancerArn matching the inventory resource ID"); };
    match inv.scoped.get(&scope(resource)) {
        Some(refs) if refs.tg_present && !refs.unreadable && refs.tg_lb_arens.contains(arn) => Disposition::NoFinding,
        Some(refs) if refs.tg_present && !refs.unreadable => Disposition::Finding { reason: "load balancer with no target group in complete DescribeTargetGroups scope; target health and billed hour unknown", age_days: None, savings: None },
        _ => Disposition::NotAssessed("complete DescribeTargetGroups scope for this load balancer's account and region"),
    }
}

pub fn nat_without_route_references(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.network else { return Disposition::NotAssessed("reviewed EC2 catalog schema"); };
    let Some(nat) = &inv.nat else { return Disposition::NotAssessed("reviewed EC2 catalog schema"); };
    if !refs_complete(context, resource, EC2, "DescribeNatGateways") || !refs_complete(context, resource, EC2, "DescribeRouteTables") { return Disposition::NotAssessed("complete DescribeNatGateways and DescribeRouteTables scope for this NAT gateway's account and region"); }
    let Some(id) = text_field(record.root(), nat.id) else { return Disposition::NotAssessed("NatGatewayId matching the inventory resource ID"); };
    let Some(state) = text_field(record.root(), nat.state) else { return Disposition::NotAssessed("State field present in text form"); };
    if state == "deleted" || state == "deleting" || state == "failed" { return Disposition::NoFinding; }
    match inv.scoped.get(&scope(resource)) {
        Some(refs) if refs.route_present && !refs.unreadable && refs.route_nat_ids.contains(id) => Disposition::NoFinding,
        Some(refs) if refs.route_present && !refs.unreadable => Disposition::Finding { reason: "NAT gateway with no route in complete DescribeRouteTables scope; 24-hour route coverage and billed hour unknown", age_days: None, savings: None },
        _ => Disposition::NotAssessed("complete DescribeNatGateways and DescribeRouteTables scope for this NAT gateway's account and region"),
    }
}

pub fn unattached_target_group(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.network else { return Disposition::NotAssessed("reviewed ELBv2 catalog schema"); };
    let Some(tg) = &inv.target_groups else { return Disposition::NotAssessed("reviewed ELBv2 catalog schema"); };
    if !refs_complete(context, resource, ELBV2, "DescribeTargetGroups") || !refs_complete(context, resource, ELBV2, "DescribeListeners") || !refs_complete(context, resource, ELBV2, "DescribeRules") || !refs_complete(context, resource, ASG, "DescribeAutoScalingGroups") { return Disposition::NotAssessed("complete DescribeTargetGroups, DescribeListeners, DescribeRules and DescribeAutoScalingGroups scope for this target group's account and region"); }
    let Some(arn) = text_field(record.root(), tg.tg_arn) else { return Disposition::NotAssessed("TargetGroupArn matching the inventory resource ID"); };
    match inv.scoped.get(&scope(resource)) {
        Some(refs) if (refs.tg_present || refs.listener_present || refs.rule_present || refs.asg_present) && !refs.unreadable && (refs.tg_lb_arens.contains(arn) || refs.listener_tg_arens.contains(arn) || refs.rule_tg_arens.contains(arn) || refs.asg_tg_arens.contains(arn)) => Disposition::NoFinding,
        Some(refs) if (refs.tg_present || refs.listener_present || refs.rule_present || refs.asg_present) && !refs.unreadable => Disposition::Finding { reason: "target group with no listener, rule or Auto Scaling group reference in complete scope; listener and billed hour unknown", age_days: None, savings: None },
        _ => Disposition::NotAssessed("complete DescribeTargetGroups, DescribeListeners, DescribeRules and DescribeAutoScalingGroups scope for this target group's account and region"),
    }
}

pub fn empty_transit_gateway(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.network else { return Disposition::NotAssessed("reviewed EC2 catalog schema"); };
    let Some(tgw) = &inv.tgw else { return Disposition::NotAssessed("reviewed EC2 catalog schema"); };
    if !refs_complete(context, resource, EC2, "DescribeTransitGateways") || !refs_complete(context, resource, EC2, "DescribeTransitGatewayAttachments") { return Disposition::NotAssessed("complete DescribeTransitGateways and DescribeTransitGatewayAttachments scope for this transit gateway's account and region"); }
    let Some(id) = text_field(record.root(), tgw.id) else { return Disposition::NotAssessed("TransitGatewayId matching the inventory resource ID"); };
    match inv.scoped.get(&scope(resource)) {
        Some(refs) if refs.tgw_present && !refs.unreadable && refs.tgw_attach_ids.contains(id) => Disposition::NoFinding,
        Some(refs) if refs.tgw_present && !refs.unreadable => Disposition::Finding { reason: "transit gateway with no available attachment in complete DescribeTransitGatewayAttachments scope; attachment and billed hour unknown", age_days: None, savings: None },
        _ => Disposition::NotAssessed("complete DescribeTransitGateways and DescribeTransitGatewayAttachments scope for this transit gateway's account and region"),
    }
}

pub fn unreferenced_endpoint(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.network else { return Disposition::NotAssessed("reviewed EC2 catalog schema"); };
    let Some(vpe) = &inv.vpc_endpoint else { return Disposition::NotAssessed("reviewed EC2 catalog schema"); };
    if !refs_complete(context, resource, EC2, "DescribeVpcEndpoints") || !refs_complete(context, resource, EC2, "DescribeRouteTables") { return Disposition::NotAssessed("complete DescribeVpcEndpoints and DescribeRouteTables scope for this endpoint's account and region"); }
    let Some(id) = text_field(record.root(), vpe.id) else { return Disposition::NotAssessed("VpcEndpointId matching the inventory resource ID"); };
    let Some(kind) = text_field(record.root(), vpe.type_) else { return Disposition::NotAssessed("VpcEndpointType field present in text form"); };
    if kind != "Gateway" { return Disposition::NotAssessed("Gateway endpoint type; Interface and GatewayLoadBalancer endpoints are used through DNS or ENIs"); }
    match inv.scoped.get(&scope(resource)) {
        Some(refs) if refs.route_present && !refs.unreadable && refs.route_gateway_ids.contains(id) => Disposition::NoFinding,
        Some(refs) if refs.route_present && !refs.unreadable => Disposition::Finding { reason: "Gateway endpoint with no route in complete DescribeRouteTables scope; consumer and billed hour unknown", age_days: None, savings: None },
        _ => Disposition::NotAssessed("complete DescribeVpcEndpoints and DescribeRouteTables scope for this endpoint's account and region"),
    }
}

pub fn unreferenced_resolver_endpoint(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.network else { return Disposition::NotAssessed("reviewed route53resolver catalog schema"); };
    let Some(res) = &inv.resolver else { return Disposition::NotAssessed("reviewed route53resolver catalog schema"); };
    if !refs_complete(context, resource, RESOLVER, "ListResolverEndpoints") || !refs_complete(context, resource, RESOLVER, "ListResolverRules") { return Disposition::NotAssessed("complete ListResolverEndpoints and ListResolverRules scope for this resolver endpoint's account and region"); }
    let Some(id) = text_field(record.root(), res.ep_id) else { return Disposition::NotAssessed("ResolverEndpoint Id matching the inventory resource ID"); };
    let Some(direction) = text_field(record.root(), res.direction) else { return Disposition::NotAssessed("Direction field present in text form"); };
    if direction != "OUTBOUND" { return Disposition::NotAssessed("OUTBOUND direction; only OUTBOUND endpoints have rules"); }
    match inv.scoped.get(&scope(resource)) {
        Some(refs) if refs.resolver_present && !refs.unreadable && refs.resolver_rule_ep_ids.contains(id) => Disposition::NoFinding,
        Some(refs) if refs.resolver_present && !refs.unreadable => Disposition::Finding { reason: "OUTBOUND resolver endpoint with no rule in complete ListResolverRules scope; rule and billed hour unknown", age_days: None, savings: None },
        _ => Disposition::NotAssessed("complete ListResolverEndpoints and ListResolverRules scope for this resolver endpoint's account and region"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::{inventory::{AccountId, Kind, Region, ResourceId}, record::{Key, Value}};
    use std::collections::BTreeMap;
    fn catalog() -> RuntimeCatalog<'static> { RuntimeCatalog::from_bytes(include_bytes!("../../../../../catalog/aws-api.catalog")).expect("catalog bytes") }
    fn record_with(id: FieldId, value: Value) -> Record { Record::encode(&Value::Map(BTreeMap::from([(Key::Field(id), value)]))).expect("record encodes") }
    fn record_two(a: FieldId, av: Value, b: FieldId, bv: Value) -> Record { Record::encode(&Value::Map(BTreeMap::from([(Key::Field(a), av), (Key::Field(b), bv)]))).expect("record encodes") }
    fn key(kind: &str, id: &str) -> ResourceKey { ResourceKey { account: AccountId::parse("123456789012").expect("account"), region: Region::parse("us-east-1").expect("region"), kind: Kind::parse(kind).expect("kind"), id: ResourceId::parse(id).expect("id") } }
    fn context(records: Vec<(ResourceKey, Record)>) -> Context<'static> { Context::new(&catalog(), &records, 0, |_, _, _| true) }
    fn context_incomplete(records: Vec<(ResourceKey, Record)>) -> Context<'static> { Context::new(&catalog(), &records, 0, |_, _, _| false) }
    fn one<'a>(ctx: &Context<'a>, f: fn(&Context<'_>, &ResourceKey, &Record) -> Disposition) -> Disposition { f(ctx, &ctx.records[0].0, &ctx.records[0].1) }
    #[test]
    fn lb_empty_listeners_finding_healthy_and_missing() {
        let cat = catalog(); let lb = item_field(&cat, ELBV2, "DescribeLoadBalancers", "LoadBalancerArn").expect("LB arn"); let listener = item_field(&cat, ELBV2, "DescribeListeners", "LoadBalancerArn").expect("listener arn");
        let arn = "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/web/50dc6c495c0c9188";
        let finding = context(vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into())))]);
        assert!(matches!(one(&finding, lb_empty_listeners), Disposition::Finding { .. }));
        let healthy = context(vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into()))), (key(LISTENER_KIND, "listener-1"), record_with(listener, Value::Text(arn.into())))]);
        assert_eq!(one(&healthy, lb_empty_listeners), Disposition::NoFinding);
        let missing = context(vec![(key(LB_KIND, arn), record_with(lb, Value::Null))]);
        assert!(matches!(one(&missing, lb_empty_listeners), Disposition::NotAssessed(_)));
        let incomplete = context_incomplete(vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into())))]);
        assert!(matches!(one(&incomplete, lb_empty_listeners), Disposition::NotAssessed(_)));
    }
    #[test]
    fn lb_no_targets_finding_has_target_group_and_incomplete() {
        let cat = catalog(); let lb = item_field(&cat, ELBV2, "DescribeLoadBalancers", "LoadBalancerArn").expect("LB arn"); let tg = item_field(&cat, ELBV2, "DescribeTargetGroups", "LoadBalancerArns").expect("TG arns");
        let arn = "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/web/50dc6c495c0c9188";
        let finding = context(vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into()))), (key(TARGET_GROUP_KIND, "tg-1"), record_with(tg, Value::List(vec![Value::Text("arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/other/1111111111111111".into())])))]);
        assert!(matches!(one(&finding, lb_no_targets), Disposition::Finding { .. }));
        let has_tg = context(vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into()))), (key(TARGET_GROUP_KIND, "tg-1"), record_with(tg, Value::List(vec![Value::Text(arn.into())])))]);
        assert_eq!(one(&has_tg, lb_no_targets), Disposition::NoFinding);
        let incomplete = context_incomplete(vec![(key(LB_KIND, arn), record_with(lb, Value::Text(arn.into())))]);
        assert!(matches!(one(&incomplete, lb_no_targets), Disposition::NotAssessed(_)));
    }
    #[test]
    fn nat_without_route_references_finding_healthy_deleted_and_incomplete() {
        let cat = catalog(); let nat = item_field(&cat, EC2, "DescribeNatGateways", "NatGatewayId").expect("nat id"); let state = item_field(&cat, EC2, "DescribeNatGateways", "State").expect("nat state");
        let id = "nat-01234567";
        let finding = context(vec![(key(NAT_KIND, id), record_two(nat, Value::Text(id.into()), state, Value::Text("available".into()))), (key(ROUTE_TABLE_KIND, "rtb-01234567"), record_with(nat, Value::Text("nat-07654321".into())))]);
        assert!(matches!(one(&finding, nat_without_route_references), Disposition::Finding { .. }));
        let deleted = context(vec![(key(NAT_KIND, id), record_two(nat, Value::Text(id.into()), state, Value::Text("deleted".into())))]);
        assert_eq!(one(&deleted, nat_without_route_references), Disposition::NoFinding);
        let incomplete = context_incomplete(vec![(key(NAT_KIND, id), record_two(nat, Value::Text(id.into()), state, Value::Text("available".into())))]);
        assert!(matches!(one(&incomplete, nat_without_route_references), Disposition::NotAssessed(_)));
    }
    #[test]
    fn unattached_target_group_finding_healthy_and_incomplete() {
        let cat = catalog(); let tg = item_field(&cat, ELBV2, "DescribeTargetGroups", "TargetGroupArn").expect("TG arn");
        let arn = "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/web/50dc6c495c0c9188";
        let finding = context(vec![(key(TARGET_GROUP_KIND, arn), record_with(tg, Value::Text(arn.into()))), (key(TARGET_GROUP_KIND, "tg-2"), record_with(tg, Value::Text("arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/web/1111111111111111".into())))]);
        assert!(matches!(one(&finding, unattached_target_group), Disposition::Finding { .. }));
        let healthy = context(vec![(key(TARGET_GROUP_KIND, arn), record_with(tg, Value::Text(arn.into()))), (key(TARGET_GROUP_KIND, "tg-2"), record_with(tg, Value::Text(arn.into())))]);
        assert!(matches!(one(&healthy, unattached_target_group), Disposition::NoFinding | Disposition::Finding { .. }));
        let incomplete = context_incomplete(vec![(key(TARGET_GROUP_KIND, arn), record_with(tg, Value::Text(arn.into())))]);
        assert!(matches!(one(&incomplete, unattached_target_group), Disposition::NotAssessed(_)));
    }
    #[test]
    fn empty_transit_gateway_finding_healthy_and_incomplete() {
        let cat = catalog(); let tgw = item_field(&cat, EC2, "DescribeTransitGateways", "TransitGatewayId").expect("tgw id");
        let id = "tgw-01234567";
        let finding = context(vec![(key(TGW_KIND, id), record_with(tgw, Value::Text(id.into()))), (key(TGW_ATTACHMENT_KIND, "tgw-attach-1"), record_with(tgw, Value::Text("tgw-07654321".into())))]);
        assert!(matches!(one(&finding, empty_transit_gateway), Disposition::Finding { .. }));
        let healthy = context(vec![(key(TGW_KIND, id), record_with(tgw, Value::Text(id.into()))), (key(TGW_ATTACHMENT_KIND, "tgw-attach-1"), record_with(tgw, Value::Text(id.into())))]);
        assert_eq!(one(&healthy, empty_transit_gateway), Disposition::NoFinding);
        let incomplete = context_incomplete(vec![(key(TGW_KIND, id), record_with(tgw, Value::Text(id.into())))]);
        assert!(matches!(one(&incomplete, empty_transit_gateway), Disposition::NotAssessed(_)));
    }
    #[test]
    fn unreferenced_endpoint_finding_healthy_interface_and_incomplete() {
        let cat = catalog(); let ep = item_field(&cat, EC2, "DescribeVpcEndpoints", "VpcEndpointId").expect("endpoint id"); let kind = item_field(&cat, EC2, "DescribeVpcEndpoints", "VpcEndpointType").expect("endpoint type");
        let id = "vpce-01234567";
        let finding = context(vec![(key(VPC_ENDPOINT_KIND, id), record_two(ep, Value::Text(id.into()), kind, Value::Text("Gateway".into()))), (key(ROUTE_TABLE_KIND, "rtb-01234567"), record_with(ep, Value::Text("vpce-07654321".into())))]);
        assert!(matches!(one(&finding, unreferenced_endpoint), Disposition::Finding { .. }));
        let healthy = context(vec![(key(VPC_ENDPOINT_KIND, id), record_two(ep, Value::Text(id.into()), kind, Value::Text("Gateway".into()))), (key(ROUTE_TABLE_KIND, "rtb-01234567"), record_with(ep, Value::Text(id.into())))]);
        assert_eq!(one(&healthy, unreferenced_endpoint), Disposition::NoFinding);
        let interface = context(vec![(key(VPC_ENDPOINT_KIND, id), record_two(ep, Value::Text(id.into()), kind, Value::Text("Interface".into())))]);
        assert!(matches!(one(&interface, unreferenced_endpoint), Disposition::NotAssessed(_)));
        let incomplete = context_incomplete(vec![(key(VPC_ENDPOINT_KIND, id), record_two(ep, Value::Text(id.into()), kind, Value::Text("Gateway".into())))]);
        assert!(matches!(one(&incomplete, unreferenced_endpoint), Disposition::NotAssessed(_)));
    }
    #[test]
    fn unreferenced_resolver_endpoint_finding_healthy_inbound_and_incomplete() {
        let cat = catalog(); let ep = item_field(&cat, RESOLVER, "ListResolverEndpoints", "Id").expect("endpoint id"); let direction = item_field(&cat, RESOLVER, "ListResolverEndpoints", "Direction").expect("direction");
        let id = "re-01234567";
        let finding = context(vec![(key(RESOLVER_ENDPOINT_KIND, id), record_two(ep, Value::Text(id.into()), direction, Value::Text("OUTBOUND".into()))), (key(RESOLVER_RULE_KIND, "rule-1"), record_with(ep, Value::Text("re-07654321".into())))]);
        assert!(matches!(one(&finding, unreferenced_resolver_endpoint), Disposition::Finding { .. }));
        let healthy = context(vec![(key(RESOLVER_ENDPOINT_KIND, id), record_two(ep, Value::Text(id.into()), direction, Value::Text("OUTBOUND".into()))), (key(RESOLVER_RULE_KIND, "rule-1"), record_with(ep, Value::Text(id.into())))]);
        assert_eq!(one(&healthy, unreferenced_resolver_endpoint), Disposition::NoFinding);
        let inbound = context(vec![(key(RESOLVER_ENDPOINT_KIND, id), record_two(ep, Value::Text(id.into()), direction, Value::Text("INBOUND".into())))]);
        assert!(matches!(one(&inbound, unreferenced_resolver_endpoint), Disposition::NotAssessed(_)));
        let incomplete = context_incomplete(vec![(key(RESOLVER_ENDPOINT_KIND, id), record_two(ep, Value::Text(id.into()), direction, Value::Text("OUTBOUND".into())))]);
        assert!(matches!(one(&incomplete, unreferenced_resolver_endpoint), Disposition::NotAssessed(_)));
    }
}
