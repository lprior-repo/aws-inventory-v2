use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateGatewayRoute",
            deferred_missing_binding(
                &["gatewayRouteName", "meshName", "virtualGatewayName", "spec"],
                "Creates a gateway route. A gateway route is attached to a virtual gateway and routes traffic to an existing virtual service. If a route matches a request, it can distribute traffic to a target virtual service. For more…",
            ),
        ),
        (
            "CreateMesh",
            deferred_missing_binding(
                &["meshName"],
                "Creates a service mesh. A service mesh is a logical boundary for network traffic between services that are represented by resources within the mesh. After you create your service mesh, you can create virtual services, virtual…",
            ),
        ),
        (
            "CreateRoute",
            deferred_missing_binding(
                &["routeName", "meshName", "virtualRouterName", "spec"],
                "Creates a route that is associated with a virtual router. You can route several different protocols and define a retry policy for a route. Traffic can be routed to one or more virtual nodes. For more information about routes, see…",
            ),
        ),
        (
            "CreateVirtualGateway",
            deferred_missing_binding(
                &["virtualGatewayName", "meshName", "spec"],
                "Creates a virtual gateway. A virtual gateway allows resources outside your mesh to communicate to resources that are inside your mesh. The virtual gateway represents an Envoy proxy running in an Amazon ECS task, in a Kubernetes…",
            ),
        ),
        (
            "CreateVirtualNode",
            deferred_missing_binding(
                &["virtualNodeName", "meshName", "spec"],
                "Creates a virtual node within a service mesh. A virtual node acts as a logical pointer to a particular task group, such as an Amazon ECS service or a Kubernetes deployment. When you create a virtual node, you can specify the…",
            ),
        ),
        (
            "CreateVirtualRouter",
            deferred_missing_binding(
                &["virtualRouterName", "meshName", "spec"],
                "Creates a virtual router within a service mesh. Specify a listener for any inbound traffic that your virtual router receives. Create a virtual router for each protocol and port that you need to route. Virtual routers handle…",
            ),
        ),
        (
            "CreateVirtualService",
            deferred_missing_binding(
                &["virtualServiceName", "meshName", "spec"],
                "Creates a virtual service within a service mesh. A virtual service is an abstraction of a real service that is provided by a virtual node directly or indirectly by means of a virtual router. Dependent services call your virtual…",
            ),
        ),
        (
            "DeleteGatewayRoute",
            deferred_missing_binding(
                &["gatewayRouteName", "meshName", "virtualGatewayName"],
                "Deletes an existing gateway route.",
            ),
        ),
        (
            "DeleteMesh",
            deferred_missing_binding(
                &["meshName"],
                "Deletes an existing service mesh. You must delete all resources (virtual services, routes, virtual routers, and virtual nodes) in the service mesh before you can delete the mesh itself.",
            ),
        ),
        (
            "DeleteRoute",
            deferred_missing_binding(
                &["routeName", "meshName", "virtualRouterName"],
                "Deletes an existing route.",
            ),
        ),
        (
            "DeleteVirtualGateway",
            deferred_missing_binding(
                &["virtualGatewayName", "meshName"],
                "Deletes an existing virtual gateway. You cannot delete a virtual gateway if any gateway routes are associated to it.",
            ),
        ),
        (
            "DeleteVirtualNode",
            deferred_missing_binding(
                &["virtualNodeName", "meshName"],
                "Deletes an existing virtual node. You must delete any virtual services that list a virtual node as a service provider before you can delete the virtual node itself.",
            ),
        ),
        (
            "DeleteVirtualRouter",
            deferred_missing_binding(
                &["virtualRouterName", "meshName"],
                "Deletes an existing virtual router. You must delete any routes associated with the virtual router before you can delete the router itself.",
            ),
        ),
        (
            "DeleteVirtualService",
            deferred_missing_binding(
                &["virtualServiceName", "meshName"],
                "Deletes an existing virtual service.",
            ),
        ),
        (
            "DescribeGatewayRoute",
            deferred_missing_binding(
                &["gatewayRouteName", "meshName", "virtualGatewayName"],
                "Describes an existing gateway route.",
            ),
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
                ..read(
                    "mesh",
                    Identity::Arn(path("metadata.arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeRoute",
            deferred_missing_binding(
                &["routeName", "meshName", "virtualRouterName"],
                "Describes an existing route.",
            ),
        ),
        (
            "DescribeVirtualGateway",
            deferred_missing_binding(
                &["virtualGatewayName", "meshName"],
                "Describes an existing virtual gateway.",
            ),
        ),
        (
            "DescribeVirtualNode",
            deferred_missing_binding(
                &["virtualNodeName", "meshName"],
                "Describes an existing virtual node.",
            ),
        ),
        (
            "DescribeVirtualRouter",
            deferred_missing_binding(
                &["virtualRouterName", "meshName"],
                "Describes an existing virtual router.",
            ),
        ),
        (
            "DescribeVirtualService",
            deferred_missing_binding(
                &["virtualServiceName", "meshName"],
                "Describes an existing virtual service.",
            ),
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
                ..read(
                    "gatewayRoutes",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListMeshes",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "meshes",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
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
                ..read(
                    "routes",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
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
                ..read(
                    "virtualGateways",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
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
                ..read(
                    "virtualNodes",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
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
                ..read(
                    "virtualRouters",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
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
                ..read(
                    "virtualServices",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Associates the specified tags to a resource with the specified resourceArn . If existing tags on a resource aren't specified in the request parameters, they aren't changed. When a resource is deleted, the tags associated with…",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Deletes specified tags from a resource.",
            ),
        ),
        (
            "UpdateGatewayRoute",
            deferred_missing_binding(
                &["gatewayRouteName", "meshName", "virtualGatewayName", "spec"],
                "Updates an existing gateway route that is associated to a specified virtual gateway in a service mesh.",
            ),
        ),
        (
            "UpdateMesh",
            deferred_missing_binding(&["meshName"], "Updates an existing service mesh."),
        ),
        (
            "UpdateRoute",
            deferred_missing_binding(
                &["routeName", "meshName", "virtualRouterName", "spec"],
                "Updates an existing route for a specified service mesh and virtual router.",
            ),
        ),
        (
            "UpdateVirtualGateway",
            deferred_missing_binding(
                &["virtualGatewayName", "meshName", "spec"],
                "Updates an existing virtual gateway in a specified service mesh.",
            ),
        ),
        (
            "UpdateVirtualNode",
            deferred_missing_binding(
                &["virtualNodeName", "meshName", "spec"],
                "Updates an existing virtual node in a specified service mesh.",
            ),
        ),
        (
            "UpdateVirtualRouter",
            deferred_missing_binding(
                &["virtualRouterName", "meshName", "spec"],
                "Updates an existing virtual router in a specified service mesh.",
            ),
        ),
        (
            "UpdateVirtualService",
            deferred_missing_binding(
                &["virtualServiceName", "meshName", "spec"],
                "Updates an existing virtual service in a specified service mesh.",
            ),
        ),
    ])
}
