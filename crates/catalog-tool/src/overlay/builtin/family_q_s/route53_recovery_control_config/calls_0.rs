use super::super::construction::{Input, Inventory, arn};
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[
    arn("ListClusters", "Clusters", "ClusterArn").scope(Scope::Account),
    arn("ListControlPanels", "ControlPanels", "ControlPanelArn").scope(Scope::Account),
    arn(
        "ListRoutingControls",
        "RoutingControls",
        "RoutingControlArn",
    )
    .input(&[Input::Parent(
        "ControlPanelArn",
        "ListControlPanels",
        "ControlPanelArn",
    )])
    .scope(Scope::Account),
];
