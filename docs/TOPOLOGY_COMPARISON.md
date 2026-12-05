# Topology map capability comparison

The native AWS inventory map answers which stored resource relationships connect a selection and which resources can reach it. Datadog's Service Map uses observed service traffic. ServiceNow Dependency Views uses configuration items and their CMDB relationships. The same resources can produce different maps because each product collects different evidence.

| Operator task | Datadog Service Map | ServiceNow Dependency Views | Makepad AWS inventory |
|---|---|---|---|
| Identify what connects two nodes | Inspect dependencies between instrumented services | Inspect relationships between configuration items | Read directed resource edges. Search for a bounded path between two resources and copy each hop's identities, relationship, and source. |
| Narrow the map | Scope the service map with service facets | Filter configuration items and relationship types | Filter the loaded neighborhood by relationship text and incoming or outgoing direction. Inventory supports account, region, resource kind, and tag filters. |
| Explore beyond the current view | Pivot from a service to its dependencies | Expand a configuration item beyond the current levels | Select a neighbor to load its neighborhood. Incoming impact traces up to three hops and reports a lower bound when capped. |
| Inspect operational evidence | Monitor state and APM evidence | Indicators and related records, including incidents and outages | Resource configuration, collection coverage and freshness, and relationship provenance. Runtime traffic, latency, monitor state, and incident overlays are gaps. |
| Assess rendering performance | No matched benchmark in this comparison | No matched benchmark in this comparison | Local timings describe the measured fixture, build and renderer. A product-to-product speed comparison requires matched workloads and hardware. |

[Datadog Service Map](https://docs.datadoghq.com/tracing/services/services_map/), [ServiceNow Dependency Views](https://www.servicenow.com/docs/r/servicenow-platform/dependency-views/c_BusinesssServiceManagementMaps.html), [ServiceNow map filters](https://www.servicenow.com/docs/r/servicenow-platform/dependency-views/t_FilterViewNGBSMMap.html), and [ServiceNow map indicators](https://www.servicenow.com/docs/r/servicenow-platform/dependency-views/t_CreateModifyNGBSMMapIndicators.html).

## Directed graph layout

Graphviz `dot` provides a layout reference independent of the inventory products. It ranks directed graphs, tries to reduce crossings and edge lengths, and supports clusters. The Makepad relationship view ranks resources along their stored edges, draws arrows and marks cycle back edges. A single layout can contain cycles in the underlying AWS data. Large-map crossing quality, parallel-edge label separation, and cluster readability have yet to be compared on identical graphs. [Graphviz dot](https://graphviz.org/docs/layouts/dot/)

The PostgreSQL fixture supplies a small graph that can be checked edge for edge in either renderer.

| Source | Relationship | Destination |
|---|---|---|
| checkout-app-primary ENI | in_subnet | checkout-private-a |
| checkout-primary-db | in_subnet | checkout-private-a |
| checkout-private-a | in_vpc | checkout-prod-vpc |

Selecting the subnet in Makepad shows three recorded edges. Incoming keeps the ENI and database. Outgoing keeps the VPC. Typing `in_subnet` with both directions enabled keeps the two incoming edges. Each edge in this fixture carries `aws-config` provenance. [Fixture](../crates/cmdb-ui/tests/operations/topology.sql) · [Native interaction checks](../crates/cmdb-ui/tests/operations/topology.makepad)
