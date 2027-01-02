use super::*;
use inventory_core::record::{Key, Record, Value};
use std::collections::BTreeMap;

fn id(value: u32) -> Result<FieldId, RecordError> {
    FieldId::new(value)
}

fn test_fields() -> Result<RouteTableFields, RecordError> {
    Ok(RouteTableFields {
        route_table_id: None,
        vpc_id: None,
        associations: None,
        routes: None,
        subnet_id: Some(id(20)?),
        association_id: Some(id(21)?),
        association_state: Some(id(22)?),
        state: Some(id(23)?),
        main: Some(id(24)?),
        destination: [Some(id(1)?), Some(id(2)?), Some(id(3)?)],
        target: [
            Some((id(10)?, "gateway")),
            Some((id(11)?, "nat-gateway")),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ],
    })
}

fn item(fields: impl IntoIterator<Item = (u32, Value)>) -> Result<Value, RecordError> {
    fields
        .into_iter()
        .map(|(field, value)| Ok((Key::Field(id(field)?), value)))
        .collect::<Result<BTreeMap<_, _>, RecordError>>()
        .map(Value::Map)
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

#[test]
fn list_item_evidence_never_combines_siblings() -> Result<(), Box<dyn std::error::Error>> {
    let fields = test_fields()?;
    let rows = inventory_core::record::encode_list(&[
        item([(1, text("10.0.0.0/8"))])?,
        item([(10, text("igw-1"))])?,
        item([(1, text("192.0.2.0/24")), (10, text("igw-2"))])?,
    ])?;
    let list = inventory_core::record::ListRef::from_bytes(&rows)?;
    let mut evidence = Vec::new();
    evidence.try_reserve_exact(list.count()?)?;
    for value in list.try_iter()? {
        let ValueRef::Map(item) = value? else {
            return Err("route item was not a map".into());
        };
        evidence.push(RouteItemEvidence::extract(&fields, item));
    }
    assert_eq!(evidence.len(), 3);
    assert_eq!(
        evidence[0].destination,
        RouteTextEvidence::Value("10.0.0.0/8")
    );
    assert_eq!(evidence[0].target, RouteTargetEvidence::Missing);
    assert_eq!(evidence[1].destination, RouteTextEvidence::Missing);
    assert_eq!(
        evidence[1].target,
        RouteTargetEvidence::Value {
            kind: "gateway",
            id: "igw-1"
        }
    );
    assert_eq!(
        evidence[2].destination,
        RouteTextEvidence::Value("192.0.2.0/24")
    );
    assert_eq!(
        evidence[2].target,
        RouteTargetEvidence::Value {
            kind: "gateway",
            id: "igw-2"
        }
    );
    Ok(())
}

#[test]
fn route_item_evidence_distinguishes_absent_invalid_ambiguous_and_recovery()
-> Result<(), Box<dyn std::error::Error>> {
    let fields = test_fields()?;
    test_route_item_absent_invalid(fields)
}

fn test_route_item_absent_invalid(
    fields: RouteTableFields,
) -> Result<(), Box<dyn std::error::Error>> {
    let absent = Record::encode(&item([])?)?;
    let absent_evidence = RouteItemEvidence::extract(&fields, absent.root());
    assert_eq!(absent_evidence.destination, RouteTextEvidence::Missing);
    assert_eq!(absent_evidence.target, RouteTargetEvidence::Missing);

    let invalid = Record::encode(&item([(1, Value::Int(3)), (10, text(""))])?)?;
    let invalid_evidence = RouteItemEvidence::extract(&fields, invalid.root());
    assert_eq!(invalid_evidence.destination, RouteTextEvidence::Invalid);
    assert_eq!(invalid_evidence.target, RouteTargetEvidence::Invalid);

    let valid_and_malformed = Record::encode(&item([
        (1, text("10.0.0.0/8")),
        (2, Value::Bool(true)),
        (10, text("igw-1")),
        (11, Value::Bool(true)),
    ])?)?;
    let evidence = RouteItemEvidence::extract(&fields, valid_and_malformed.root());
    assert_eq!(evidence.destination, RouteTextEvidence::Ambiguous);
    assert_eq!(evidence.target, RouteTargetEvidence::Ambiguous);
    assert_eq!(
        RouteTextEvidence::Ambiguous,
        RouteItemEvidence::extract(&fields, valid_and_malformed.root()).destination,
    );
    test_route_item_ambiguous_recovery(&fields)
}

fn test_route_item_ambiguous_recovery(
    fields: &RouteTableFields,
) -> Result<(), Box<dyn std::error::Error>> {
    let ambiguous = Record::encode(&item([
        (1, text("10.0.0.0/8")),
        (2, text("2001:db8::/32")),
        (10, text("igw-1")),
        (11, text("nat-1")),
    ])?)?;
    let ambiguous_evidence = RouteItemEvidence::extract(fields, ambiguous.root());
    assert_eq!(ambiguous_evidence.destination, RouteTextEvidence::Ambiguous);
    assert_eq!(ambiguous_evidence.target, RouteTargetEvidence::Ambiguous);

    let recovered = Record::encode(&item([(1, text("10.0.0.0/8")), (10, text("igw-1"))])?)?;
    let recovered_evidence = RouteItemEvidence::extract(fields, recovered.root());
    assert_eq!(
        recovered_evidence.destination,
        RouteTextEvidence::Value("10.0.0.0/8")
    );
    assert_eq!(
        recovered_evidence.target,
        RouteTargetEvidence::Value {
            kind: "gateway",
            id: "igw-1"
        },
    );
    let recovered_route = recovered_evidence
        .into_route()
        .map_err(|reason| format!("{reason:?}"))?;
    assert_eq!(recovered_route.destination, "10.0.0.0/8");
    assert_eq!(recovered_route.target_id, "igw-1");

    Ok(())
}

#[test]
fn association_authority_requires_explicit_state_and_same_item_subnet()
-> Result<(), Box<dyn std::error::Error>> {
    let fields = test_fields()?;
    let associated = Value::Map(BTreeMap::from([(Key::Field(id(23)?), text("associated"))]));
    let valid = Record::encode(&item([
        (20, text("subnet-1")),
        (22, associated.clone()),
        (24, Value::Bool(false)),
    ])?)?;
    let evidence = RouteAssociationItemEvidence::extract(&fields, valid.root());
    assert_eq!(evidence.main, RouteBoolEvidence::Value(false));
    assert_eq!(
        evidence.main_association(),
        Ok(Some(MainAssociation::NotMain))
    );
    assert_eq!(
        evidence.association_state,
        RouteAssociationStateEvidence::Value("associated")
    );
    assert_eq!(evidence.subnet_id, RouteTextEvidence::Value("subnet-1"));
    assert_eq!(
        evidence
            .subnet_association()
            .map_err(|reason| format!("{reason:?}"))?
            .map(|value| value.subnet_id),
        Some("subnet-1"),
    );

    let sibling_only = inventory_core::record::encode_list(&[
        item([(20, text("subnet-1"))])?,
        item([(22, associated)])?,
    ])?;
    let sibling_list = inventory_core::record::ListRef::from_bytes(&sibling_only)?;
    for value in sibling_list.try_iter()? {
        let ValueRef::Map(item) = value? else {
            return Err("association item was not a map".into());
        };
        let next_evidence = RouteAssociationItemEvidence::extract(&fields, item);
        assert_ne!(
            (next_evidence.association_state, next_evidence.subnet_id),
            (
                RouteAssociationStateEvidence::Value("associated"),
                RouteTextEvidence::Value("subnet-1"),
            ),
        );
        assert!(next_evidence.subnet_association().is_err());
    }

    test_association_state_failures(fields)
}

fn test_association_state_failures(
    fields: RouteTableFields,
) -> Result<(), Box<dyn std::error::Error>> {
    let missing_association_state = Record::encode(&item([(24, Value::Bool(false))])?)?;
    let evidence = RouteAssociationItemEvidence::extract(&fields, missing_association_state.root());
    assert_eq!(
        evidence.association_state,
        RouteAssociationStateEvidence::MissingAssociationState,
    );
    assert_eq!(
        evidence.main_association(),
        Err(RouteFactReason::MissingAssociationState),
    );

    let absent_state = Record::encode(&item([
        (22, Value::Map(BTreeMap::new())),
        (24, Value::Bool(false)),
    ])?)?;
    let next_evidence = RouteAssociationItemEvidence::extract(&fields, absent_state.root());
    assert_eq!(next_evidence.main, RouteBoolEvidence::Value(false));
    assert_eq!(
        next_evidence.main_association(),
        Err(RouteFactReason::MissingAssociationStateValue),
    );
    assert_eq!(
        next_evidence.association_state,
        RouteAssociationStateEvidence::MissingState
    );
    assert_eq!(
        next_evidence.subnet_association(),
        Err(RouteFactReason::MissingAssociationStateValue),
    );

    let not_associated = Value::Map(BTreeMap::from([(Key::Field(id(23)?), text("associating"))]));
    let incomplete = Record::encode(&item([
        (20, text("subnet-2")),
        (22, not_associated),
        (24, Value::Bool(false)),
    ])?)?;
    let extracted_evidence = RouteAssociationItemEvidence::extract(&fields, incomplete.root());
    assert_eq!(
        extracted_evidence
            .subnet_association()
            .map_err(|reason| format!("{reason:?}"))?,
        None
    );
    assert_eq!(
        extracted_evidence
            .main_association()
            .map_err(|reason| format!("{reason:?}"))?,
        None
    );
    test_main_uncertainty(fields)
}

fn test_main_uncertainty(fields: RouteTableFields) -> Result<(), Box<dyn std::error::Error>> {
    let associated_no_main = Record::encode(&item([
        (20, text("subnet-3")),
        (
            22,
            Value::Map(BTreeMap::from([(Key::Field(id(23)?), text("associated"))])),
        ),
    ])?)?;
    let evidence = RouteAssociationItemEvidence::extract(&fields, associated_no_main.root());
    assert_eq!(evidence.main, RouteBoolEvidence::Missing);
    assert_eq!(
        evidence.main_association(),
        Err(RouteFactReason::MissingAssociationMain)
    );
    assert_eq!(
        evidence.subnet_association(),
        Err(RouteFactReason::MissingAssociationMain)
    );

    let invalid_main = Record::encode(&item([
        (20, text("subnet-3")),
        (
            22,
            Value::Map(BTreeMap::from([(Key::Field(id(23)?), text("associated"))])),
        ),
        (24, text("false")),
    ])?)?;
    let next_evidence = RouteAssociationItemEvidence::extract(&fields, invalid_main.root());
    assert_eq!(next_evidence.main, RouteBoolEvidence::Invalid);
    assert_eq!(
        next_evidence.subnet_association(),
        Err(RouteFactReason::InvalidAssociationMain)
    );
    test_association_state_values(fields)
}

fn test_association_state_values(
    fields: RouteTableFields,
) -> Result<(), Box<dyn std::error::Error>> {
    let missing_state = Record::encode(&item([
        (20, text("subnet-2")),
        (22, Value::Map(BTreeMap::new())),
        (24, Value::Bool(false)),
    ])?)?;
    let evidence = RouteAssociationItemEvidence::extract(&fields, missing_state.root());
    assert_eq!(
        evidence.subnet_association(),
        Err(RouteFactReason::MissingAssociationStateValue),
    );

    let invalid_state = Record::encode(&item([
        (20, text("subnet-2")),
        (22, Value::Int(2)),
        (24, Value::Bool(false)),
    ])?)?;
    let next_evidence = RouteAssociationItemEvidence::extract(&fields, invalid_state.root());
    assert_eq!(
        next_evidence.association_state,
        RouteAssociationStateEvidence::InvalidAssociationState,
    );
    assert_eq!(
        next_evidence.subnet_association(),
        Err(RouteFactReason::InvalidAssociationState),
    );

    let invalid_state_value = Record::encode(&item([
        (20, text("subnet-2")),
        (
            22,
            Value::Map(BTreeMap::from([(Key::Field(id(23)?), Value::Int(1))])),
        ),
        (24, Value::Bool(false)),
    ])?)?;
    let route_evidence = RouteAssociationItemEvidence::extract(&fields, invalid_state_value.root());
    assert_eq!(
        route_evidence.association_state,
        RouteAssociationStateEvidence::InvalidState
    );
    assert_eq!(
        route_evidence.subnet_association(),
        Err(RouteFactReason::InvalidAssociationStateValue),
    );

    let competing_state = Record::encode(&item([
        (20, text("subnet-2")),
        (
            22,
            Value::Map(BTreeMap::from([
                (Key::Field(id(23)?), text("associated")),
                (Key::Field(id(25)?), text("disassociated")),
            ])),
        ),
        (24, Value::Bool(false)),
    ])?)?;
    let matched_evidence = RouteAssociationItemEvidence::extract(&fields, competing_state.root());
    assert_eq!(
        matched_evidence.association_state,
        RouteAssociationStateEvidence::Value("associated")
    );
    assert_eq!(
        matched_evidence.subnet_association().unwrap(),
        Some(SubnetAssociation {
            subnet_id: "subnet-2",
            association_id: None,
        })
    );
    Ok(())
}

#[test]
fn malformed_route_list_items_never_create_evidence() -> Result<(), Box<dyn std::error::Error>> {
    let fields = test_fields()?;
    let rows = inventory_core::record::encode_list(&[
        Value::Int(7),
        item([(1, text("10.0.0.0/8")), (10, text("igw-1"))])?,
    ])?;
    let list = inventory_core::record::ListRef::from_bytes(&rows)?;
    let mut routes = Vec::new();
    let mut budget = MAX_ROUTE_ROWS;
    assert_eq!(
        parse_routes(&fields, list, &mut budget, &mut routes),
        Err(RouteFactReason::UnexpectedFieldType),
    );
    assert!(routes.is_empty());
    Ok(())
}

#[test]
fn route_parser_enforces_capacity_before_processing_items() -> Result<(), Box<dyn std::error::Error>>
{
    test_capacity_case(2, true)?;
    test_capacity_case(1, false)
}

fn test_capacity_case(budget: usize, succeeds: bool) -> Result<(), Box<dyn std::error::Error>> {
    let fields = test_fields()?;
    let rows = inventory_core::record::encode_list(&[
        item([(1, text("10.0.0.0/8")), (10, text("igw-1"))])?,
        item([(1, text("192.0.2.0/24")), (10, text("igw-2"))])?,
    ])?;
    let list = inventory_core::record::ListRef::from_bytes(&rows)?;
    let mut remaining = budget;
    let mut routes = Vec::new();
    match (
        parse_routes(&fields, list, &mut remaining, &mut routes),
        succeeds,
    ) {
        (Ok(()), true) => {
            assert_eq!(remaining, 0);
            assert_eq!(routes.len(), 2);
        }
        (Err(RouteFactReason::RouteItemLimit), false) => assert!(routes.is_empty()),
        (result, expected) => {
            return Err(format!(
                "unexpected bounded parse outcome: {result:?}, expected success={expected}"
            )
            .into());
        }
    }
    Ok(())
}

#[test]
fn duplicate_routes_fail_closed_and_collisions_are_distinguished()
-> Result<(), Box<dyn std::error::Error>> {
    let route_a = VpcRoute {
        destination: "10.0.0.0/8",
        target_kind: "gateway",
        target_id: "igw-1",
        state: Some("active"),
    };
    let duplicate = VpcRoute {
        destination: "10.0.0.0/8",
        target_kind: "gateway",
        target_id: "igw-1",
        state: Some("blackhole"),
    };
    let collision = VpcRoute {
        destination: "10.0.0.0/8",
        target_kind: "nat-gateway",
        target_id: "nat-1",
        state: Some("active"),
    };
    let distinct = VpcRoute {
        destination: "192.0.2.0/24",
        target_kind: "gateway",
        target_id: "igw-2",
        state: None,
    };
    assert_eq!(
        route_a.duplicate_reason(duplicate),
        Some(RouteFactReason::DuplicateRouteDestination)
    );
    assert_eq!(
        route_a.duplicate_reason(collision),
        Some(RouteFactReason::RouteDestinationCollision)
    );
    assert_eq!(route_a.duplicate_reason(distinct), None);
    Ok(())
}

fn instance_route_fields() -> Result<RouteTableFields, Box<dyn std::error::Error>> {
    let mut fields = test_fields()?;
    let mut targets = fields.target.iter_mut();
    let (Some(interface), Some(instance)) = (targets.nth(2), targets.nth(4)) else {
        return Err("route target slots missing".into());
    };
    *interface = Some((id(12)?, "network-interface"));
    *instance = Some((id(17)?, "instance"));
    Ok(fields)
}

fn route_target_of(
    fields: &RouteTableFields,
    entries: impl IntoIterator<Item = (u32, Value)>,
) -> Result<String, Box<dyn std::error::Error>> {
    let record = Record::encode(&item(entries)?)?;
    Ok(format!(
        "{:?}",
        RouteItemEvidence::extract(&fields, record.root()).target
    ))
}

#[test]
fn instance_route_with_its_network_interface_resolves_to_the_instance()
-> Result<(), Box<dyn std::error::Error>> {
    let fields = instance_route_fields()?;
    let nat_instance = Record::encode(&item([
        (1, text("0.0.0.0/0")),
        (17, text("i-1")),
        (12, text("eni-1")),
    ])?)?;
    let evidence = RouteItemEvidence::extract(&fields, nat_instance.root());
    if evidence.target
        != (RouteTargetEvidence::Value {
            kind: "instance",
            id: "i-1",
        })
    {
        return Err(format!("instance route target was {:?}", evidence.target).into());
    }
    let route = evidence
        .into_route()
        .map_err(|reason| format!("{reason:?}"))?;
    if route.target_id != "i-1" {
        return Err(format!("instance route resolved to {}", route.target_id).into());
    }
    let cases = [
        (
            route_target_of(&fields, [(1, text("0.0.0.0/0")), (12, text("eni-1"))])?,
            format!(
                "{:?}",
                RouteTargetEvidence::Value {
                    kind: "network-interface",
                    id: "eni-1",
                }
            ),
        ),
        (
            route_target_of(
                &fields,
                [
                    (1, text("0.0.0.0/0")),
                    (10, text("igw-1")),
                    (17, text("i-1")),
                ],
            )?,
            format!("{:?}", RouteTargetEvidence::Ambiguous),
        ),
        (
            route_target_of(
                &fields,
                [
                    (1, text("0.0.0.0/0")),
                    (12, text("eni-1")),
                    (17, text("i-1")),
                    (10, text("igw-1")),
                ],
            )?,
            format!("{:?}", RouteTargetEvidence::Ambiguous),
        ),
    ];
    for (actual, expected) in cases {
        if actual != expected {
            return Err(format!("route target {actual} != {expected}").into());
        }
    }
    Ok(())
}
