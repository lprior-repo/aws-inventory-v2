use crate::kind_map::OperationMapping;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    OperationMapping {
        service: "network-security-manager",
        operation: "ListDeployments",
        kind: "AWS::NetworkSecurityManager::Deployment",
    },
    OperationMapping {
        service: "network-security-manager",
        operation: "GetDeployment",
        kind: "AWS::NetworkSecurityManager::Deployment",
    },
    OperationMapping {
        service: "network-security-manager",
        operation: "ListDeploymentSnapshots",
        kind: "AWS::ApiOnly::NetworkSecurityManagerDeploymentSnapshot",
    },
    OperationMapping {
        service: "network-security-manager",
        operation: "ListResourceSynchronizationStatuses",
        kind: "AWS::ApiOnly::NetworkSecurityManagerResourceSyncStatus",
    },
    OperationMapping {
        service: "network-security-manager",
        operation: "GetPolicy",
        kind: "AWS::NetworkSecurityManager::Policy",
    },
    OperationMapping {
        service: "network-security-manager",
        operation: "ListPolicySnapshots",
        kind: "AWS::ApiOnly::NetworkSecurityManagerPolicySnapshot",
    },
    OperationMapping {
        service: "network-security-manager",
        operation: "GetRule",
        kind: "AWS::NetworkSecurityManager::Rule",
    },
    OperationMapping {
        service: "network-security-manager",
        operation: "ListRuleSnapshots",
        kind: "AWS::ApiOnly::NetworkSecurityManagerRuleSnapshot",
    },
    OperationMapping {
        service: "network-security-manager",
        operation: "GetScope",
        kind: "AWS::NetworkSecurityManager::Scope",
    },
    OperationMapping {
        service: "network-security-manager",
        operation: "ListScopeSnapshots",
        kind: "AWS::ApiOnly::NetworkSecurityManagerScopeSnapshot",
    },
    OperationMapping {
        service: "networkflowmonitor",
        operation: "ListMonitors",
        kind: "AWS::NetworkFlowMonitor::Monitor",
    },
    OperationMapping {
        service: "networkflowmonitor",
        operation: "ListScopes",
        kind: "AWS::NetworkFlowMonitor::Scope",
    },
    OperationMapping {
        service: "networkmanager",
        operation: "DescribeGlobalNetworks",
        kind: "AWS::NetworkManager::GlobalNetwork",
    },
    OperationMapping {
        service: "networkmanager",
        operation: "ListAttachments",
        kind: "AWS::ApiOnly::NetworkManagerAttachment",
    },
    OperationMapping {
        service: "networkmanager",
        operation: "ListConnectPeers",
        kind: "AWS::NetworkManager::ConnectPeer",
    },
    OperationMapping {
        service: "networkmanager",
        operation: "ListCoreNetworks",
        kind: "AWS::NetworkManager::CoreNetwork",
    },
    OperationMapping {
        service: "networkmanager",
        operation: "ListPeerings",
        kind: "AWS::ApiOnly::NetworkManagerPeering",
    },
    OperationMapping {
        service: "networkmanager",
        operation: "GetSites",
        kind: "AWS::NetworkManager::Site",
    },
    OperationMapping {
        service: "networkmanager",
        operation: "GetDevices",
        kind: "AWS::NetworkManager::Device",
    },
    OperationMapping {
        service: "networkmanager",
        operation: "GetLinks",
        kind: "AWS::NetworkManager::Link",
    },
    OperationMapping {
        service: "networkmanager",
        operation: "GetConnections",
        kind: "AWS::ApiOnly::NetworkManagerConnection",
    },
    OperationMapping {
        service: "networkmonitor",
        operation: "ListMonitors",
        kind: "AWS::NetworkMonitor::Monitor",
    },
    OperationMapping {
        service: "notifications",
        operation: "ListNotificationConfigurations",
        kind: "AWS::Notifications::NotificationConfiguration",
    },
    OperationMapping {
        service: "notifications",
        operation: "ListManagedNotificationConfigurations",
        kind: "AWS::ApiOnly::ManagedNotificationConfiguration",
    },
    OperationMapping {
        service: "notifications",
        operation: "ListNotificationHubs",
        kind: "AWS::Notifications::NotificationHub",
    },
    OperationMapping {
        service: "notifications",
        operation: "ListManagedNotificationEvents",
        kind: "AWS::ApiOnly::ManagedNotificationEvent",
    },
    OperationMapping {
        service: "notifications",
        operation: "ListNotificationEvents",
        kind: "AWS::ApiOnly::NotificationEvent",
    },
    OperationMapping {
        service: "notifications",
        operation: "ListManagedNotificationChannelAssociations",
        kind: "AWS::ApiOnly::ManagedNotificationChannelAssociation",
    },
    OperationMapping {
        service: "notificationscontacts",
        operation: "ListEmailContacts",
        kind: "AWS::NotificationsContacts::EmailContact",
    },
    OperationMapping {
        service: "nova-act",
        operation: "ListWorkflowDefinitions",
        kind: "AWS::NovaAct::WorkflowDefinition",
    },
    OperationMapping {
        service: "oam",
        operation: "ListLinks",
        kind: "AWS::Oam::Link",
    },
    OperationMapping {
        service: "oam",
        operation: "ListSinks",
        kind: "AWS::Oam::Sink",
    },
];
