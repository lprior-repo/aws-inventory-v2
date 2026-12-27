use super::support::*;
use std::collections::BTreeMap;

const MESH: &[&str] = &["meshName", "meshOwner"];
const NEXT: Option<(&str, &str)> = Some(("nextToken", "nextToken"));

fn expand_arn(
    parent: &str,
    members: &[&str],
    items: &str,
    arn: &str,
    paging: Option<(&str, &str)>,
) -> Result<OperationOverlay, NameError> {
    let bind = members
        .iter()
        .map(|member| {
            Ok((
                path(member)?,
                Binding::From {
                    operation: name(parent)?,
                    path: path(member)?,
                },
            ))
        })
        .collect::<Result<BTreeMap<_, _>, NameError>>()?;
    Ok(OperationOverlay {
        class: Some(OverlayClass::Expand),
        bind,
        queryable: vec![path(arn)?],
        ..super::regional_arn(items, arn, paging)?
    })
}

fn list_children(
    parent: &str,
    members: &[&str],
    items: &str,
) -> Result<OperationOverlay, NameError> {
    expand_arn(parent, members, items, "arn", NEXT)
}

fn list_arn(items: &str) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        queryable: vec![path("arn")?],
        ..super::regional_arn(items, "arn", NEXT)?
    })
}

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeMesh",
            expand_arn("ListMeshes", MESH, "mesh", "metadata.arn", None)?,
        ),
        (
            "ListGatewayRoutes",
            list_children(
                "ListVirtualGateways",
                &["meshName", "virtualGatewayName", "meshOwner"],
                "gatewayRoutes",
            )?,
        ),
        ("ListMeshes", list_arn("meshes")?),
        (
            "ListRoutes",
            list_children(
                "ListVirtualRouters",
                &["meshName", "virtualRouterName", "meshOwner"],
                "routes",
            )?,
        ),
        (
            "ListVirtualGateways",
            list_children("ListMeshes", MESH, "virtualGateways")?,
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListVirtualNodes",
            list_children("ListMeshes", MESH, "virtualNodes")?,
        ),
        (
            "ListVirtualRouters",
            list_children("ListMeshes", MESH, "virtualRouters")?,
        ),
        (
            "ListVirtualServices",
            list_children("ListMeshes", MESH, "virtualServices")?,
        ),
    ])
}

reviewed_deferrals! {
    "CreateGatewayRoute" => Requires(&["gatewayRouteName", "meshName", "virtualGatewayName", "spec"], "Creates a gateway route. A gateway route is attached to a virtual gateway and routes traffic to an existing virtual service. If a route matches a request, it can distribute traffic to a target virtual service. For more…"),
    "CreateMesh" => Requires(&["meshName"], "Creates a service mesh. A service mesh is a logical boundary for network traffic between services that are represented by resources within the mesh. After you create your service mesh, you can create virtual services, virtual…"),
    "CreateRoute" => Requires(&["routeName", "meshName", "virtualRouterName", "spec"], "Creates a route that is associated with a virtual router. You can route several different protocols and define a retry policy for a route. Traffic can be routed to one or more virtual nodes. For more information about routes, see…"),
    "CreateVirtualGateway" => Requires(&["virtualGatewayName", "meshName", "spec"], "Creates a virtual gateway. A virtual gateway allows resources outside your mesh to communicate to resources that are inside your mesh. The virtual gateway represents an Envoy proxy running in an Amazon ECS task, in a Kubernetes…"),
    "CreateVirtualNode" => Requires(&["virtualNodeName", "meshName", "spec"], "Creates a virtual node within a service mesh. A virtual node acts as a logical pointer to a particular task group, such as an Amazon ECS service or a Kubernetes deployment. When you create a virtual node, you can specify the…"),
    "CreateVirtualRouter" => Requires(&["virtualRouterName", "meshName", "spec"], "Creates a virtual router within a service mesh. Specify a listener for any inbound traffic that your virtual router receives. Create a virtual router for each protocol and port that you need to route. Virtual routers handle…"),
    "CreateVirtualService" => Requires(&["virtualServiceName", "meshName", "spec"], "Creates a virtual service within a service mesh. A virtual service is an abstraction of a real service that is provided by a virtual node directly or indirectly by means of a virtual router. Dependent services call your virtual…"),
    "DeleteGatewayRoute" => Requires(&["gatewayRouteName", "meshName", "virtualGatewayName"], "Deletes an existing gateway route."),
    "DeleteMesh" => Requires(&["meshName"], "Deletes an existing service mesh. You must delete all resources (virtual services, routes, virtual routers, and virtual nodes) in the service mesh before you can delete the mesh itself."),
    "DeleteRoute" => Requires(&["routeName", "meshName", "virtualRouterName"], "Deletes an existing route."),
    "DeleteVirtualGateway" => Requires(&["virtualGatewayName", "meshName"], "Deletes an existing virtual gateway. You cannot delete a virtual gateway if any gateway routes are associated to it."),
    "DeleteVirtualNode" => Requires(&["virtualNodeName", "meshName"], "Deletes an existing virtual node. You must delete any virtual services that list a virtual node as a service provider before you can delete the virtual node itself."),
    "DeleteVirtualRouter" => Requires(&["virtualRouterName", "meshName"], "Deletes an existing virtual router. You must delete any routes associated with the virtual router before you can delete the router itself."),
    "DeleteVirtualService" => Requires(&["virtualServiceName", "meshName"], "Deletes an existing virtual service."),
    "DescribeGatewayRoute" => Requires(&["gatewayRouteName", "meshName", "virtualGatewayName"], "Describes an existing gateway route."),
    "DescribeRoute" => Requires(&["routeName", "meshName", "virtualRouterName"], "Describes an existing route."),
    "DescribeVirtualGateway" => Requires(&["virtualGatewayName", "meshName"], "Describes an existing virtual gateway."),
    "DescribeVirtualNode" => Requires(&["virtualNodeName", "meshName"], "Describes an existing virtual node."),
    "DescribeVirtualRouter" => Requires(&["virtualRouterName", "meshName"], "Describes an existing virtual router."),
    "DescribeVirtualService" => Requires(&["virtualServiceName", "meshName"], "Describes an existing virtual service."),
    "ListTagsForResource" => Requires(&["resourceArn"], "List the tags for an App Mesh resource."),
    "TagResource" => Requires(&["resourceArn", "tags"], "Associates the specified tags to a resource with the specified resourceArn . If existing tags on a resource aren't specified in the request parameters, they aren't changed. When a resource is deleted, the tags associated with…"),
    "UntagResource" => Requires(&["resourceArn", "tagKeys"], "Deletes specified tags from a resource."),
    "UpdateGatewayRoute" => Requires(&["gatewayRouteName", "meshName", "virtualGatewayName", "spec"], "Updates an existing gateway route that is associated to a specified virtual gateway in a service mesh."),
    "UpdateMesh" => Requires(&["meshName"], "Updates an existing service mesh."),
    "UpdateRoute" => Requires(&["routeName", "meshName", "virtualRouterName", "spec"], "Updates an existing route for a specified service mesh and virtual router."),
    "UpdateVirtualGateway" => Requires(&["virtualGatewayName", "meshName", "spec"], "Updates an existing virtual gateway in a specified service mesh."),
    "UpdateVirtualNode" => Requires(&["virtualNodeName", "meshName", "spec"], "Updates an existing virtual node in a specified service mesh."),
    "UpdateVirtualRouter" => Requires(&["virtualRouterName", "meshName", "spec"], "Updates an existing virtual router in a specified service mesh."),
    "UpdateVirtualService" => Requires(&["virtualServiceName", "meshName", "spec"], "Updates an existing virtual service in a specified service mesh."),
}
