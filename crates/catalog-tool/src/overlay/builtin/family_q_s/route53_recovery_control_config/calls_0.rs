use super::super::construction::{Input, Inventory, ResourceIdentity};
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListClusters",
        items: "Clusters",
        identity: ResourceIdentity::Arn("ClusterArn"),
        scope: Scope::Account,
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListControlPanels",
        items: "ControlPanels",
        identity: ResourceIdentity::Arn("ControlPanelArn"),
        scope: Scope::Account,
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListRoutingControls",
        items: "RoutingControls",
        identity: ResourceIdentity::Arn("RoutingControlArn"),
        scope: Scope::Account,
        input: &[Input::Parent(
            "ControlPanelArn",
            "ListControlPanels",
            "ControlPanelArn",
        )],
        ..Inventory::NEXT_REGION
    },
];
