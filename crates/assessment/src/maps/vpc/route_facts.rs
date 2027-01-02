use inventory_core::catalog::Catalog;
use inventory_core::inventory::{Observation, ResourceKey};
use inventory_core::record::{FieldId, MapRef, RecordError, ValueRef};

pub const MAX_ROUTE_ROWS: usize = 16_384;
pub const MAX_ROUTE_TABLES: usize = 4_096;
pub const MAX_ROUTE_OBSERVATIONS: usize = 65_536;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteCollection {
    Missing,
    Present,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteFactReason {
    CatalogFieldUnavailable,
    MalformedRecord,
    UnexpectedFieldType,
    MissingRouteTableId,
    RouteTableVpcMismatch,
    RouteTableVpcIdMissing,
    MainAssociationAmbiguous,
    RouteItemLimit,
    RouteDestinationAmbiguous,
    RouteTargetAmbiguous,
    MissingRouteDestination,
    MissingRouteTarget,
    InvalidRouteDestination,
    InvalidRouteTarget,
    InvalidRouteState,
    RouteStateAmbiguous,
    MalformedRouteState,
    DuplicateRouteDestination,
    RouteDestinationCollision,
    MissingAssociationState,
    MissingAssociationStateValue,
    InvalidAssociationState,
    InvalidAssociationStateValue,
    MalformedAssociationState,
    MissingAssociationMain,
    MissingAssociationSubnet,
    DuplicateSubnetAssociation,
    InvalidAssociationMain,
    InvalidAssociationSubnet,
    InvalidAssociationId,
    AmbiguousAssociationId,
    AmbiguousAssociationSubnet,
    MalformedAssociationSubnet,
    AssociationStateAmbiguous,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainAssociation {
    Unobserved,
    NotMain,
    Main,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubnetAssociation<'a> {
    pub subnet_id: &'a str,
    pub association_id: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VpcRoute<'a> {
    pub destination: &'a str,
    pub target_kind: &'static str,
    pub target_id: &'a str,
    pub state: Option<&'a str>,
}

impl VpcRoute<'_> {
    #[must_use]
    pub fn duplicate_reason(self, other: Self) -> Option<RouteFactReason> {
        if self.destination != other.destination {
            return None;
        }
        if self.target_kind == other.target_kind && self.target_id == other.target_id {
            Some(RouteFactReason::DuplicateRouteDestination)
        } else {
            Some(RouteFactReason::RouteDestinationCollision)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteTextEvidence<'a> {
    Missing,
    Invalid,
    Ambiguous,
    Malformed,
    Value(&'a str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteTargetEvidence<'a> {
    Missing,
    Invalid,
    Ambiguous,
    Malformed,
    Value { kind: &'static str, id: &'a str },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteItemEvidence<'a> {
    pub destination: RouteTextEvidence<'a>,
    pub target: RouteTargetEvidence<'a>,
    pub state: RouteTextEvidence<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteBoolEvidence {
    Missing,
    Invalid,
    Malformed,
    Value(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteAssociationStateEvidence<'a> {
    MissingAssociationState,
    InvalidAssociationState,
    MissingState,
    InvalidState,
    AmbiguousState,
    Malformed,
    Value(&'a str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteAssociationItemEvidence<'a> {
    pub main: RouteBoolEvidence,
    pub association_state: RouteAssociationStateEvidence<'a>,
    pub subnet_id: RouteTextEvidence<'a>,
    pub association_id: RouteTextEvidence<'a>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RouteFactStatus<'a> {
    Unobserved,
    Invalid(RouteFactReason),
    Observed {
        main_association: MainAssociation,
        subnet_associations: Box<[SubnetAssociation<'a>]>,
        routes: Box<[VpcRoute<'a>]>,
    },
}

#[derive(Debug)]
pub struct VpcRouteFacts<'a> {
    pub source: &'a Observation,
    pub associations_collection: RouteCollection,
    pub routes_collection: RouteCollection,
    pub status: RouteFactStatus<'a>,
}

impl PartialEq for VpcRouteFacts<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.source.key() == other.source.key()
            && self.associations_collection == other.associations_collection
            && self.routes_collection == other.routes_collection
            && self.status == other.status
    }
}

impl Eq for VpcRouteFacts<'_> {}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteAssociationReason {
    SubnetNotObserved,
    SubnetVpcIdMissing,
    SubnetVpcMismatch,
    MalformedSubnetRecord,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteAssociationResolution<'a> {
    Resolved(&'a ResourceKey),
    Unresolved(RouteAssociationReason),
}

#[derive(Clone, Copy, Debug)]
pub struct VpcRouteAssociation<'a> {
    pub source: &'a Observation,
    pub subnet_id: &'a str,
    pub association_id: Option<&'a str>,
    pub resolution: RouteAssociationResolution<'a>,
}

impl PartialEq for VpcRouteAssociation<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.source.key() == other.source.key()
            && self.subnet_id == other.subnet_id
            && self.association_id == other.association_id
            && self.resolution == other.resolution
    }
}

impl Eq for VpcRouteAssociation<'_> {}

#[derive(Clone, Copy)]
pub struct RouteTableFields {
    route_table_id: Option<FieldId>,
    vpc_id: Option<FieldId>,
    associations: Option<FieldId>,
    routes: Option<FieldId>,
    subnet_id: Option<FieldId>,
    association_id: Option<FieldId>,
    association_state: Option<FieldId>,
    state: Option<FieldId>,
    main: Option<FieldId>,
    destination: [Option<FieldId>; 3],
    target: [Option<(FieldId, &'static str)>; 12],
}

impl RouteTableFields {
    pub fn resolve(catalog: Catalog<'_>) -> Result<Self, RouteFactReason> {
        Ok(Self {
            route_table_id: field(&catalog, "RouteTableId")?,
            vpc_id: field(&catalog, "VpcId")?,
            associations: field(&catalog, "Associations")?,
            routes: field(&catalog, "Routes")?,
            subnet_id: field(&catalog, "SubnetId")?,
            association_id: field(&catalog, "RouteTableAssociationId")?,
            association_state: field(&catalog, "AssociationState")?,
            state: field(&catalog, "State")?,
            main: field(&catalog, "Main")?,
            destination: [
                field(&catalog, "DestinationCidrBlock")?,
                field(&catalog, "DestinationIpv6CidrBlock")?,
                field(&catalog, "DestinationPrefixListId")?,
            ],
            target: [
                target_field(&catalog, "GatewayId", "gateway")?,
                target_field(&catalog, "NatGatewayId", "nat-gateway")?,
                target_field(&catalog, "NetworkInterfaceId", "network-interface")?,
                target_field(&catalog, "TransitGatewayId", "transit-gateway")?,
                target_field(&catalog, "VpcPeeringConnectionId", "vpc-peering-connection")?,
                target_field(&catalog, "CarrierGatewayId", "carrier-gateway")?,
                target_field(&catalog, "LocalGatewayId", "local-gateway")?,
                target_field(&catalog, "InstanceId", "instance")?,
                target_field(
                    &catalog,
                    "EgressOnlyInternetGatewayId",
                    "egress-only-internet-gateway",
                )?,
                target_field(&catalog, "CoreNetworkArn", "core-network")?,
                target_field(&catalog, "OdbNetworkArn", "odb-network")?,
                target_field(&catalog, "IpAddress", "ip-address")?,
            ],
        })
    }

    pub fn route_table_vpc_id(
        self,
        route_table: &Observation,
    ) -> Result<Option<&str>, RouteFactReason> {
        if route_table.key().kind.as_str() != "AWS::EC2::RouteTable" {
            return Ok(None);
        }
        text(route_table.record().root(), self.vpc_id)
    }

    pub fn parse<'a>(
        self,
        source: &'a Observation,
        expected_vpc_id: &str,
        row_budget: &mut usize,
    ) -> (RouteCollection, RouteCollection, RouteFactStatus<'a>) {
        match self.parse_inner(source, expected_vpc_id, row_budget) {
            Ok((associations, routes, status)) => (associations, routes, status),
            Err(reason) => (
                RouteCollection::Missing,
                RouteCollection::Missing,
                RouteFactStatus::Invalid(reason),
            ),
        }
    }

    fn parse_inner<'a>(
        self,
        source: &'a Observation,
        expected_vpc_id: &str,
        row_budget: &mut usize,
    ) -> Result<(RouteCollection, RouteCollection, RouteFactStatus<'a>), RouteFactReason> {
        let root = source.record().root();
        let route_table_id =
            text(root, self.route_table_id)?.ok_or(RouteFactReason::MissingRouteTableId)?;
        if route_table_id != source.key().id.as_str() {
            return Err(RouteFactReason::MissingRouteTableId);
        }
        let Some(vpc_id) = text(root, self.vpc_id)? else {
            return Err(RouteFactReason::RouteTableVpcIdMissing);
        };
        if vpc_id != expected_vpc_id {
            return Err(RouteFactReason::RouteTableVpcMismatch);
        }
        let (associations_collection, associations) = list(root, self.associations)?;
        let (routes_collection, routes) = list(root, self.routes)?;
        if associations.is_none() && routes.is_none() {
            return Ok((
                associations_collection,
                routes_collection,
                RouteFactStatus::Unobserved,
            ));
        }
        let mut main_association = MainAssociation::Unobserved;
        let mut subnet_associations = Vec::new();
        let mut route_rows = Vec::new();
        if let Some(present_associations) = associations {
            parse_associations(
                &self,
                present_associations,
                row_budget,
                &mut main_association,
                &mut subnet_associations,
            )?;
        }
        if let Some(present_routes) = routes {
            parse_routes(&self, present_routes, row_budget, &mut route_rows)?;
        }
        Ok((
            associations_collection,
            routes_collection,
            RouteFactStatus::Observed {
                main_association,
                subnet_associations: subnet_associations.into_boxed_slice(),
                routes: route_rows.into_boxed_slice(),
            },
        ))
    }
}

impl<'a> RouteItemEvidence<'a> {
    pub fn extract(fields: &RouteTableFields, item: MapRef<'a>) -> Self {
        Self {
            destination: unique_route_text(item, &fields.destination),
            target: unique_route_target(item, &fields.target),
            state: route_text(item, fields.state),
        }
    }

    pub fn into_route(self) -> Result<VpcRoute<'a>, RouteFactReason> {
        if matches!(self.destination, RouteTextEvidence::Malformed)
            || matches!(self.target, RouteTargetEvidence::Malformed)
            || matches!(self.state, RouteTextEvidence::Malformed)
        {
            return Err(RouteFactReason::MalformedRecord);
        }
        let destination = match self.destination {
            RouteTextEvidence::Missing => return Err(RouteFactReason::MissingRouteDestination),
            RouteTextEvidence::Invalid => return Err(RouteFactReason::InvalidRouteDestination),
            RouteTextEvidence::Ambiguous => return Err(RouteFactReason::RouteDestinationAmbiguous),
            RouteTextEvidence::Malformed => return Err(RouteFactReason::MalformedRecord),
            RouteTextEvidence::Value(value) => value,
        };
        let (target_kind, target_id) = match self.target {
            RouteTargetEvidence::Missing => return Err(RouteFactReason::MissingRouteTarget),
            RouteTargetEvidence::Invalid => return Err(RouteFactReason::InvalidRouteTarget),
            RouteTargetEvidence::Ambiguous => return Err(RouteFactReason::RouteTargetAmbiguous),
            RouteTargetEvidence::Malformed => return Err(RouteFactReason::MalformedRecord),
            RouteTargetEvidence::Value { kind, id } => (kind, id),
        };
        let state = match self.state {
            RouteTextEvidence::Missing => None,
            RouteTextEvidence::Value(value) => Some(value),
            RouteTextEvidence::Invalid => return Err(RouteFactReason::InvalidRouteState),
            RouteTextEvidence::Ambiguous => return Err(RouteFactReason::RouteStateAmbiguous),
            RouteTextEvidence::Malformed => return Err(RouteFactReason::MalformedRecord),
        };
        Ok(VpcRoute {
            destination,
            target_kind,
            target_id,
            state,
        })
    }
}

impl<'a> RouteAssociationItemEvidence<'a> {
    pub fn extract(fields: &RouteTableFields, item: MapRef<'a>) -> Self {
        Self {
            main: route_bool(item, fields.main),
            association_state: association_state(item, fields.association_state, fields.state),
            subnet_id: route_text(item, fields.subnet_id),
            association_id: route_text(item, fields.association_id),
        }
    }

    pub fn main_association(self) -> Result<Option<MainAssociation>, RouteFactReason> {
        if !self.is_associated()? {
            return Ok(None);
        }
        match self.main {
            RouteBoolEvidence::Value(true) => Ok(Some(MainAssociation::Main)),
            RouteBoolEvidence::Value(false) => Ok(Some(MainAssociation::NotMain)),
            RouteBoolEvidence::Missing => Err(RouteFactReason::MissingAssociationMain),
            RouteBoolEvidence::Invalid => Err(RouteFactReason::InvalidAssociationMain),
            RouteBoolEvidence::Malformed => Err(RouteFactReason::MalformedRecord),
        }
    }

    fn is_associated(self) -> Result<bool, RouteFactReason> {
        match self.association_state {
            RouteAssociationStateEvidence::Value("associated") => Ok(true),
            RouteAssociationStateEvidence::Value(_) => Ok(false),
            RouteAssociationStateEvidence::MissingAssociationState => {
                Err(RouteFactReason::MissingAssociationState)
            }
            RouteAssociationStateEvidence::InvalidAssociationState => {
                Err(RouteFactReason::InvalidAssociationState)
            }
            RouteAssociationStateEvidence::MissingState => {
                Err(RouteFactReason::MissingAssociationStateValue)
            }
            RouteAssociationStateEvidence::InvalidState => {
                Err(RouteFactReason::InvalidAssociationStateValue)
            }
            RouteAssociationStateEvidence::AmbiguousState => {
                Err(RouteFactReason::AssociationStateAmbiguous)
            }
            RouteAssociationStateEvidence::Malformed => {
                Err(RouteFactReason::MalformedAssociationState)
            }
        }
    }

    pub fn subnet_association(self) -> Result<Option<SubnetAssociation<'a>>, RouteFactReason> {
        if !self.is_associated()? {
            return Ok(None);
        }
        let is_main = match self.main {
            RouteBoolEvidence::Value(value) => value,
            RouteBoolEvidence::Missing => return Err(RouteFactReason::MissingAssociationMain),
            RouteBoolEvidence::Invalid => return Err(RouteFactReason::InvalidAssociationMain),
            RouteBoolEvidence::Malformed => return Err(RouteFactReason::MalformedRecord),
        };
        if is_main {
            return Ok(None);
        }
        let subnet_id = match self.subnet_id {
            RouteTextEvidence::Value(value) => value,
            RouteTextEvidence::Missing => return Err(RouteFactReason::MissingAssociationSubnet),
            RouteTextEvidence::Invalid => return Err(RouteFactReason::InvalidAssociationSubnet),
            RouteTextEvidence::Ambiguous => {
                return Err(RouteFactReason::AmbiguousAssociationSubnet);
            }
            RouteTextEvidence::Malformed => {
                return Err(RouteFactReason::MalformedAssociationSubnet);
            }
        };
        let association_id = match self.association_id {
            RouteTextEvidence::Value(value) => Some(value),
            RouteTextEvidence::Missing => None,
            RouteTextEvidence::Invalid => return Err(RouteFactReason::InvalidAssociationId),
            RouteTextEvidence::Ambiguous => return Err(RouteFactReason::AmbiguousAssociationId),
            RouteTextEvidence::Malformed => return Err(RouteFactReason::MalformedRecord),
        };
        Ok(Some(SubnetAssociation {
            subnet_id,
            association_id,
        }))
    }
}

fn route_text<'a>(map: MapRef<'a>, field: Option<FieldId>) -> RouteTextEvidence<'a> {
    let Some(present_field) = field else {
        return RouteTextEvidence::Missing;
    };
    match map.get_field(present_field) {
        Err(_) => RouteTextEvidence::Malformed,
        Ok(None) => RouteTextEvidence::Missing,
        Ok(Some(ValueRef::Text(value))) if !value.is_empty() => RouteTextEvidence::Value(value),
        Ok(Some(_)) => RouteTextEvidence::Invalid,
    }
}

fn accumulate_route_text<'a>(
    map: MapRef<'a>,
    field: FieldId,
    count: &mut usize,
    invalid: &mut bool,
    found: &mut Option<&'a str>,
) -> Option<RouteTextEvidence<'a>> {
    match route_text(map, Some(field)) {
        RouteTextEvidence::Missing => None,
        RouteTextEvidence::Malformed => Some(RouteTextEvidence::Malformed),
        RouteTextEvidence::Invalid => {
            if *count > 0 || *invalid {
                return Some(RouteTextEvidence::Ambiguous);
            }
            *invalid = true;
            None
        }
        RouteTextEvidence::Ambiguous => Some(RouteTextEvidence::Ambiguous),
        RouteTextEvidence::Value(value) => {
            if *invalid {
                return Some(RouteTextEvidence::Ambiguous);
            }
            *count = count.saturating_add(1);
            *found = Some(value);
            if *count > 1 {
                return Some(RouteTextEvidence::Ambiguous);
            }
            None
        }
    }
}

fn unique_route_text<'a>(map: MapRef<'a>, fields: &[Option<FieldId>]) -> RouteTextEvidence<'a> {
    let mut found = None;
    let mut count = 0usize;
    let mut invalid = false;
    for field in fields.iter().flatten() {
        if let Some(ambiguous) =
            accumulate_route_text(map, *field, &mut count, &mut invalid, &mut found)
        {
            return ambiguous;
        }
    }
    match (count, invalid, found) {
        (0, false, _) => RouteTextEvidence::Missing,
        (0, true, _) | (1, true, _) => RouteTextEvidence::Invalid,
        (1, false, Some(value)) => RouteTextEvidence::Value(value),
        _ => RouteTextEvidence::Invalid,
    }
}

fn instance_with_its_interface(first: &str, second: &str) -> bool {
    matches!(
        (first, second),
        ("instance", "network-interface") | ("network-interface", "instance")
    )
}

struct RouteTargetAccumulator<'a> {
    found: Option<(&'static str, &'a str)>,
    paired: Option<(&'static str, &'a str)>,
    invalid: bool,
}

impl<'a> RouteTargetAccumulator<'a> {
    fn accumulate(
        &mut self,
        map: MapRef<'a>,
        field: FieldId,
        kind: &'static str,
    ) -> Option<RouteTargetEvidence<'a>> {
        match route_text(map, Some(field)) {
            RouteTextEvidence::Missing => None,
            RouteTextEvidence::Malformed => Some(RouteTargetEvidence::Malformed),
            RouteTextEvidence::Invalid => {
                if self.found.is_some() || self.invalid {
                    return Some(RouteTargetEvidence::Ambiguous);
                }
                self.invalid = true;
                None
            }
            RouteTextEvidence::Ambiguous => Some(RouteTargetEvidence::Ambiguous),
            RouteTextEvidence::Value(id) => {
                if self.invalid {
                    return Some(RouteTargetEvidence::Ambiguous);
                }
                match self.found {
                    None => {
                        self.found = Some((kind, id));
                        None
                    }
                    Some((first, _))
                        if self.paired.is_none() && instance_with_its_interface(first, kind) =>
                    {
                        self.paired = Some((kind, id));
                        None
                    }
                    Some(_) => Some(RouteTargetEvidence::Ambiguous),
                }
            }
        }
    }
}

fn unique_route_target<'a>(
    map: MapRef<'a>,
    fields: &[Option<(FieldId, &'static str)>],
) -> RouteTargetEvidence<'a> {
    let mut accumulator = RouteTargetAccumulator {
        found: None,
        paired: None,
        invalid: false,
    };
    for (field, kind) in fields.iter().flatten() {
        if let Some(ambiguous) = accumulator.accumulate(map, *field, kind) {
            return ambiguous;
        }
    }
    let RouteTargetAccumulator {
        found,
        paired,
        invalid,
    } = accumulator;
    match (found, paired, invalid) {
        (None, _, false) => RouteTargetEvidence::Missing,
        (_, _, true) => RouteTargetEvidence::Invalid,
        (Some((kind, id)), None, false) => RouteTargetEvidence::Value { kind, id },
        (Some(first), Some(second), false) => {
            let (kind, id) = if first.0 == "instance" { first } else { second };
            RouteTargetEvidence::Value { kind, id }
        }
    }
}

fn route_bool(map: MapRef<'_>, field: Option<FieldId>) -> RouteBoolEvidence {
    let Some(present_field) = field else {
        return RouteBoolEvidence::Missing;
    };
    match map.get_field(present_field) {
        Err(_) => RouteBoolEvidence::Malformed,
        Ok(None) => RouteBoolEvidence::Missing,
        Ok(Some(ValueRef::Bool(value))) => RouteBoolEvidence::Value(value),
        Ok(Some(_)) => RouteBoolEvidence::Invalid,
    }
}

fn association_state<'a>(
    item: MapRef<'a>,
    association_state_field: Option<FieldId>,
    state_field: Option<FieldId>,
) -> RouteAssociationStateEvidence<'a> {
    let Some(field) = association_state_field else {
        return RouteAssociationStateEvidence::MissingAssociationState;
    };
    match item.get_field(field) {
        Err(_) => RouteAssociationStateEvidence::Malformed,
        Ok(None) => RouteAssociationStateEvidence::MissingAssociationState,
        Ok(Some(ValueRef::Map(state))) => match route_text(state, state_field) {
            RouteTextEvidence::Missing => RouteAssociationStateEvidence::MissingState,
            RouteTextEvidence::Invalid => RouteAssociationStateEvidence::InvalidState,
            RouteTextEvidence::Malformed => RouteAssociationStateEvidence::Malformed,
            RouteTextEvidence::Ambiguous => RouteAssociationStateEvidence::AmbiguousState,
            RouteTextEvidence::Value(value) => RouteAssociationStateEvidence::Value(value),
        },
        Ok(Some(_)) => RouteAssociationStateEvidence::InvalidAssociationState,
    }
}

fn list<'a>(
    map: MapRef<'a>,
    field: Option<FieldId>,
) -> Result<(RouteCollection, Option<inventory_core::record::ListRef<'a>>), RouteFactReason> {
    match get(map, field)? {
        Some(ValueRef::List(rows)) => Ok((RouteCollection::Present, Some(rows))),
        None => Ok((RouteCollection::Missing, None)),
        Some(_) => Err(RouteFactReason::UnexpectedFieldType),
    }
}

fn validate_non_authoritative_association(
    evidence: &RouteAssociationItemEvidence<'_>,
) -> Result<(), RouteFactReason> {
    if let RouteBoolEvidence::Malformed = evidence.main {
        return Err(RouteFactReason::MalformedRecord);
    }
    match evidence.subnet_id {
        RouteTextEvidence::Ambiguous => return Err(RouteFactReason::AmbiguousAssociationSubnet),
        RouteTextEvidence::Malformed => return Err(RouteFactReason::MalformedAssociationSubnet),
        RouteTextEvidence::Missing | RouteTextEvidence::Invalid | RouteTextEvidence::Value(_) => {}
    }
    match evidence.association_id {
        RouteTextEvidence::Invalid => return Err(RouteFactReason::InvalidAssociationId),
        RouteTextEvidence::Ambiguous => return Err(RouteFactReason::AmbiguousAssociationId),
        RouteTextEvidence::Malformed => return Err(RouteFactReason::MalformedRecord),
        RouteTextEvidence::Missing | RouteTextEvidence::Value(_) => {}
    }
    let state = evidence.association_state;
    if matches!(
        state,
        RouteAssociationStateEvidence::MissingAssociationState
            | RouteAssociationStateEvidence::MissingState
            | RouteAssociationStateEvidence::InvalidAssociationState
            | RouteAssociationStateEvidence::InvalidState
            | RouteAssociationStateEvidence::AmbiguousState
            | RouteAssociationStateEvidence::Malformed
    ) {
        return evidence.main_association().map(|_| ());
    }
    Ok(())
}
fn parse_associations<'a>(
    fields: &RouteTableFields,
    items: inventory_core::record::ListRef<'a>,
    row_budget: &mut usize,
    main: &mut MainAssociation,
    output: &mut Vec<SubnetAssociation<'a>>,
) -> Result<(), RouteFactReason> {
    let count = items.count().map_err(record_error)?;
    charge_rows(row_budget, count)?;
    output
        .try_reserve(count)
        .map_err(|_| RouteFactReason::RouteItemLimit)?;
    for item in items.try_iter().map_err(record_error)? {
        parse_association_item(fields, item, main, output)?;
    }
    Ok(())
}

fn parse_association_item<'a>(
    fields: &RouteTableFields,
    item: Result<ValueRef<'a>, RecordError>,
    main: &mut MainAssociation,
    output: &mut Vec<SubnetAssociation<'a>>,
) -> Result<(), RouteFactReason> {
    let ValueRef::Map(map_item) = item.map_err(record_error)? else {
        return Err(RouteFactReason::UnexpectedFieldType);
    };
    let evidence = RouteAssociationItemEvidence::extract(fields, map_item);
    validate_non_authoritative_association(&evidence)?;
    match evidence.main_association()? {
        Some(MainAssociation::Main) => {
            if *main == MainAssociation::Main {
                return Err(RouteFactReason::MainAssociationAmbiguous);
            }
            *main = MainAssociation::Main;
            return Ok(());
        }
        Some(MainAssociation::NotMain) if *main == MainAssociation::Unobserved => {
            *main = MainAssociation::NotMain;
        }
        Some(MainAssociation::NotMain) => {}
        Some(MainAssociation::Unobserved) | None => return Ok(()),
    }
    let Some(association) = evidence.subnet_association()? else {
        return Ok(());
    };
    if output
        .iter()
        .any(|existing| existing.subnet_id == association.subnet_id)
    {
        return Err(RouteFactReason::DuplicateSubnetAssociation);
    }
    output
        .try_reserve(1)
        .map_err(|_| RouteFactReason::RouteItemLimit)?;
    output.push(association);
    Ok(())
}

fn parse_routes<'a>(
    fields: &RouteTableFields,
    items: inventory_core::record::ListRef<'a>,
    row_budget: &mut usize,
    output: &mut Vec<VpcRoute<'a>>,
) -> Result<(), RouteFactReason> {
    let count = items.count().map_err(record_error)?;
    charge_rows(row_budget, count)?;
    output
        .try_reserve_exact(count)
        .map_err(|_| RouteFactReason::RouteItemLimit)?;
    for item in items.try_iter().map_err(record_error)? {
        let ValueRef::Map(map_item) = item.map_err(record_error)? else {
            return Err(RouteFactReason::UnexpectedFieldType);
        };
        let route = RouteItemEvidence::extract(fields, map_item).into_route()?;
        if let Some(reason) = output
            .iter()
            .find_map(|existing| existing.duplicate_reason(route))
        {
            return Err(reason);
        }
        output.push(route);
    }
    Ok(())
}

fn target_field(
    catalog: &Catalog<'_>,
    name: &'static str,
    kind: &'static str,
) -> Result<Option<(FieldId, &'static str)>, RouteFactReason> {
    field(catalog, name).map(|field| field.map(|id| (id, kind)))
}

fn field(catalog: &Catalog<'_>, name: &'static str) -> Result<Option<FieldId>, RouteFactReason> {
    catalog
        .field_id(name)
        .map_err(|_| RouteFactReason::CatalogFieldUnavailable)
}

fn get<'a>(
    map: MapRef<'a>,
    field: Option<FieldId>,
) -> Result<Option<ValueRef<'a>>, RouteFactReason> {
    field.map_or(Ok(None), |item_field| {
        map.get_field(item_field).map_err(record_error)
    })
}

fn text<'a>(map: MapRef<'a>, field: Option<FieldId>) -> Result<Option<&'a str>, RouteFactReason> {
    match get(map, field)? {
        Some(ValueRef::Text(value)) if !value.is_empty() => Ok(Some(value)),
        Some(ValueRef::Text(_)) => Err(RouteFactReason::UnexpectedFieldType),
        Some(_) => Err(RouteFactReason::UnexpectedFieldType),
        None => Ok(None),
    }
}

fn charge_rows(row_budget: &mut usize, count: usize) -> Result<(), RouteFactReason> {
    *row_budget = row_budget
        .checked_sub(count)
        .ok_or(RouteFactReason::RouteItemLimit)?;
    Ok(())
}

fn record_error(_: RecordError) -> RouteFactReason {
    RouteFactReason::MalformedRecord
}

#[cfg(test)]
#[path = "route_facts_tests.rs"]
mod route_item_tests;
