use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateGatewayRoute",
            &["gatewayRouteName", "meshName", "virtualGatewayName", "spec"],
            "Creates a gateway route. A gateway route is attached to a virtual gateway and routes traffic to an existing virtual service. If a route matches a request, it can distribute traffic to a target virtual service. For more…",
        ),
        reviewed_missing_binding(
            "CreateMesh",
            &["meshName"],
            "Creates a service mesh. A service mesh is a logical boundary for network traffic between services that are represented by resources within the mesh. After you create your service mesh, you can create virtual services, virtual…",
        ),
        reviewed_missing_binding(
            "CreateRoute",
            &["routeName", "meshName", "virtualRouterName", "spec"],
            "Creates a route that is associated with a virtual router. You can route several different protocols and define a retry policy for a route. Traffic can be routed to one or more virtual nodes. For more information about routes, see…",
        ),
        reviewed_missing_binding(
            "CreateVirtualGateway",
            &["virtualGatewayName", "meshName", "spec"],
            "Creates a virtual gateway. A virtual gateway allows resources outside your mesh to communicate to resources that are inside your mesh. The virtual gateway represents an Envoy proxy running in an Amazon ECS task, in a Kubernetes…",
        ),
        reviewed_missing_binding(
            "CreateVirtualNode",
            &["virtualNodeName", "meshName", "spec"],
            "Creates a virtual node within a service mesh. A virtual node acts as a logical pointer to a particular task group, such as an Amazon ECS service or a Kubernetes deployment. When you create a virtual node, you can specify the…",
        ),
        reviewed_missing_binding(
            "CreateVirtualRouter",
            &["virtualRouterName", "meshName", "spec"],
            "Creates a virtual router within a service mesh. Specify a listener for any inbound traffic that your virtual router receives. Create a virtual router for each protocol and port that you need to route. Virtual routers handle…",
        ),
        reviewed_missing_binding(
            "CreateVirtualService",
            &["virtualServiceName", "meshName", "spec"],
            "Creates a virtual service within a service mesh. A virtual service is an abstraction of a real service that is provided by a virtual node directly or indirectly by means of a virtual router. Dependent services call your virtual…",
        ),
        reviewed_missing_binding(
            "DeleteGatewayRoute",
            &["gatewayRouteName", "meshName", "virtualGatewayName"],
            "Deletes an existing gateway route.",
        ),
        reviewed_missing_binding(
            "DeleteMesh",
            &["meshName"],
            "Deletes an existing service mesh. You must delete all resources (virtual services, routes, virtual routers, and virtual nodes) in the service mesh before you can delete the mesh itself.",
        ),
        reviewed_missing_binding(
            "DeleteRoute",
            &["routeName", "meshName", "virtualRouterName"],
            "Deletes an existing route.",
        ),
        reviewed_missing_binding(
            "DeleteVirtualGateway",
            &["virtualGatewayName", "meshName"],
            "Deletes an existing virtual gateway. You cannot delete a virtual gateway if any gateway routes are associated to it.",
        ),
        reviewed_missing_binding(
            "DeleteVirtualNode",
            &["virtualNodeName", "meshName"],
            "Deletes an existing virtual node. You must delete any virtual services that list a virtual node as a service provider before you can delete the virtual node itself.",
        ),
        reviewed_missing_binding(
            "DeleteVirtualRouter",
            &["virtualRouterName", "meshName"],
            "Deletes an existing virtual router. You must delete any routes associated with the virtual router before you can delete the router itself.",
        ),
        reviewed_missing_binding(
            "DeleteVirtualService",
            &["virtualServiceName", "meshName"],
            "Deletes an existing virtual service.",
        ),
        reviewed_missing_binding(
            "DescribeGatewayRoute",
            &["gatewayRouteName", "meshName", "virtualGatewayName"],
            "Describes an existing gateway route.",
        ),
        (
            "DescribeMesh",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("meshName")?,
                    Binding::From {
                        operation: name("ListMeshes")?,
                        path: path("meshName")?,
                    },
                )]
                .into_iter()
                .chain([(
                    path("meshOwner")?,
                    Binding::From {
                        operation: name("ListMeshes")?,
                        path: path("meshOwner")?,
                    },
                )])
                .collect(),
                queryable: vec![path("metadata.arn")?],
                ..super::regional_arn("mesh", "metadata.arn", None)?
            },
        ),
        reviewed_missing_binding(
            "DescribeRoute",
            &["routeName", "meshName", "virtualRouterName"],
            "Describes an existing route.",
        ),
        reviewed_missing_binding(
            "DescribeVirtualGateway",
            &["virtualGatewayName", "meshName"],
            "Describes an existing virtual gateway.",
        ),
        reviewed_missing_binding(
            "DescribeVirtualNode",
            &["virtualNodeName", "meshName"],
            "Describes an existing virtual node.",
        ),
        reviewed_missing_binding(
            "DescribeVirtualRouter",
            &["virtualRouterName", "meshName"],
            "Describes an existing virtual router.",
        ),
        reviewed_missing_binding(
            "DescribeVirtualService",
            &["virtualServiceName", "meshName"],
            "Describes an existing virtual service.",
        ),
        (
            "ListGatewayRoutes",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [
                    (
                        path("meshName")?,
                        Binding::From {
                            operation: name("ListVirtualGateways")?,
                            path: path("meshName")?,
                        },
                    ),
                    (
                        path("virtualGatewayName")?,
                        Binding::From {
                            operation: name("ListVirtualGateways")?,
                            path: path("virtualGatewayName")?,
                        },
                    ),
                    (
                        path("meshOwner")?,
                        Binding::From {
                            operation: name("ListVirtualGateways")?,
                            path: path("meshOwner")?,
                        },
                    ),
                ]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..super::regional_arn("gatewayRoutes", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListMeshes",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..super::regional_arn("meshes", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListRoutes",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [
                    (
                        path("meshName")?,
                        Binding::From {
                            operation: name("ListVirtualRouters")?,
                            path: path("meshName")?,
                        },
                    ),
                    (
                        path("virtualRouterName")?,
                        Binding::From {
                            operation: name("ListVirtualRouters")?,
                            path: path("virtualRouterName")?,
                        },
                    ),
                    (
                        path("meshOwner")?,
                        Binding::From {
                            operation: name("ListVirtualRouters")?,
                            path: path("meshOwner")?,
                        },
                    ),
                ]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..super::regional_arn("routes", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(&["resourceArn"], "List the tags for an App Mesh resource."),
        ),
        (
            "ListVirtualGateways",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("meshName")?,
                    Binding::From {
                        operation: name("ListMeshes")?,
                        path: path("meshName")?,
                    },
                )]
                .into_iter()
                .chain([(
                    path("meshOwner")?,
                    Binding::From {
                        operation: name("ListMeshes")?,
                        path: path("meshOwner")?,
                    },
                )])
                .collect(),
                queryable: vec![path("arn")?],
                ..super::regional_arn("virtualGateways", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListVirtualNodes",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("meshName")?,
                    Binding::From {
                        operation: name("ListMeshes")?,
                        path: path("meshName")?,
                    },
                )]
                .into_iter()
                .chain([(
                    path("meshOwner")?,
                    Binding::From {
                        operation: name("ListMeshes")?,
                        path: path("meshOwner")?,
                    },
                )])
                .collect(),
                queryable: vec![path("arn")?],
                ..super::regional_arn("virtualNodes", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListVirtualRouters",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("meshName")?,
                    Binding::From {
                        operation: name("ListMeshes")?,
                        path: path("meshName")?,
                    },
                )]
                .into_iter()
                .chain([(
                    path("meshOwner")?,
                    Binding::From {
                        operation: name("ListMeshes")?,
                        path: path("meshOwner")?,
                    },
                )])
                .collect(),
                queryable: vec![path("arn")?],
                ..super::regional_arn("virtualRouters", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListVirtualServices",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("meshName")?,
                    Binding::From {
                        operation: name("ListMeshes")?,
                        path: path("meshName")?,
                    },
                )]
                .into_iter()
                .chain([(
                    path("meshOwner")?,
                    Binding::From {
                        operation: name("ListMeshes")?,
                        path: path("meshOwner")?,
                    },
                )])
                .collect(),
                queryable: vec![path("arn")?],
                ..super::regional_arn("virtualServices", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        reviewed_missing_binding(
            "TagResource",
            &["resourceArn", "tags"],
            "Associates the specified tags to a resource with the specified resourceArn . If existing tags on a resource aren't specified in the request parameters, they aren't changed. When a resource is deleted, the tags associated with…",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["resourceArn", "tagKeys"],
            "Deletes specified tags from a resource.",
        ),
        reviewed_missing_binding(
            "UpdateGatewayRoute",
            &["gatewayRouteName", "meshName", "virtualGatewayName", "spec"],
            "Updates an existing gateway route that is associated to a specified virtual gateway in a service mesh.",
        ),
        (
            "UpdateMesh",
            deferred_missing_binding(&["meshName"], "Updates an existing service mesh."),
        ),
        reviewed_missing_binding(
            "UpdateRoute",
            &["routeName", "meshName", "virtualRouterName", "spec"],
            "Updates an existing route for a specified service mesh and virtual router.",
        ),
        reviewed_missing_binding(
            "UpdateVirtualGateway",
            &["virtualGatewayName", "meshName", "spec"],
            "Updates an existing virtual gateway in a specified service mesh.",
        ),
        reviewed_missing_binding(
            "UpdateVirtualNode",
            &["virtualNodeName", "meshName", "spec"],
            "Updates an existing virtual node in a specified service mesh.",
        ),
        reviewed_missing_binding(
            "UpdateVirtualRouter",
            &["virtualRouterName", "meshName", "spec"],
            "Updates an existing virtual router in a specified service mesh.",
        ),
        reviewed_missing_binding(
            "UpdateVirtualService",
            &["virtualServiceName", "meshName", "spec"],
            "Updates an existing virtual service in a specified service mesh.",
        ),
    ])
}
