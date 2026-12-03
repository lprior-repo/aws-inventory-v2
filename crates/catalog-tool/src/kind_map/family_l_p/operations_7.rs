use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "network-security-manager" => {
        "ListDeployments" => "AWS::NetworkSecurityManager::Deployment",
        "GetDeployment" => "AWS::NetworkSecurityManager::Deployment",
        "GetPolicy" => "AWS::NetworkSecurityManager::Policy",
    },
    "networkflowmonitor" => {
        "ListMonitors" => "AWS::NetworkFlowMonitor::Monitor",
        "ListScopes" => "AWS::NetworkFlowMonitor::Scope",
    },
    "networkmanager" => {
        "DescribeGlobalNetworks" => "AWS::NetworkManager::GlobalNetwork",
        "ListAttachments" => "AWS::ApiOnly::NetworkManagerAttachment",
        "ListConnectPeers" => "AWS::NetworkManager::ConnectPeer",
        "ListCoreNetworks" => "AWS::NetworkManager::CoreNetwork",
        "ListPeerings" => "AWS::ApiOnly::NetworkManagerPeering",
        "GetSites" => "AWS::NetworkManager::Site",
        "GetDevices" => "AWS::NetworkManager::Device",
        "GetLinks" => "AWS::NetworkManager::Link",
        "GetConnections" => "AWS::ApiOnly::NetworkManagerConnection",
    },
    "networkmonitor" => {
        "ListMonitors" => "AWS::NetworkMonitor::Monitor",
    },
    "notifications" => {
        "ListNotificationConfigurations" => "AWS::Notifications::NotificationConfiguration",
        "ListManagedNotificationConfigurations" => "AWS::ApiOnly::ManagedNotificationConfiguration",
        "ListNotificationHubs" => "AWS::Notifications::NotificationHub",
        "ListManagedNotificationChannelAssociations" => "AWS::ApiOnly::ManagedNotificationChannelAssociation",
    },
    "notificationscontacts" => {
        "ListEmailContacts" => "AWS::NotificationsContacts::EmailContact",
    },
    "nova-act" => {
        "ListWorkflowDefinitions" => "AWS::NovaAct::WorkflowDefinition",
    },
    "oam" => {
        "ListLinks" => "AWS::Oam::Link",
        "ListSinks" => "AWS::Oam::Sink",
    },
];
