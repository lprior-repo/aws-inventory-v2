use super::super::construction::{Input, Inventory};
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListClusters",
        "Clusters",
        "ClusterArn",
        Inventory::NEXT_REGION,
    )
    .scope(Scope::Account),
    Inventory::arn(
        "ListControlPanels",
        "ControlPanels",
        "ControlPanelArn",
        Inventory::NEXT_REGION,
    )
    .scope(Scope::Account),
    Inventory::arn(
        "ListRoutingControls",
        "RoutingControls",
        "RoutingControlArn",
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent(
        "ControlPanelArn",
        "ListControlPanels",
        "ControlPanelArn",
    )])
    .scope(Scope::Account),
];
