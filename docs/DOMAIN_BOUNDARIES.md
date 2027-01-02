# Deployment and relationship rules

The desktop starts with a snapshot of stored resources. API checks have separate outcomes and never become resources simply because a request ran. A deployed resource retains its account, region, kind and full identity. Names are for display. Two resources may share the same name.

| Crate | Responsibility |
| --- | --- |
| `inventory-deployment` | Classifies stored records with explicit evidence. Evaluates the scope and lifecycle evidence for inactive ECS revisions. |
| `inventory-assessment` | Resolves observed references against scoped resource identities. Keeps the direction, type and provenance of each link. |
| `inventory-relationships` | Computes schema counts, neighborhoods, tag memberships, pages and graph traversal from inputs in memory. |
| `inventory-read` | Reads records and collection evidence from storage. |
| `cmdb-ui` | Loads the snapshot in a worker, accepts results for the active revision, renders views and translates user actions into navigation. |

## Adding a connection

Start with the field that identifies the other resource. Resolve it in the applicable account, partition and region. An explicit cross-account reference must identify a real endpoint. Keep distinct actions even when their endpoints coincide. For example, an alarm can send both an alarm notification and a recovery notification to one topic. Keep historical activity, names and shared tags separate from direct relationships.

Test the positive pair, a missing peer, an ambiguous or foreign peer and any relevant terminal state. Confirm that the counts and the reverse drill-down agree. Retain the source field so the UI can explain the link.

## Pure projections

The `inventory-relationships` crate uses `no_std` and `alloc`. It accepts resource and edge data without database access, network calls, widget state or a clock. A directory indexes members and linked endpoints once per projection. Paging reads the requested slice and clamps stale page numbers when a refresh reduces the total. Shared tags use exact key and value pairs and a hub per pair, avoiding a clique among resources with common metadata.

Keep network and storage adapters outside this crate. Move a rule into the domain layer when its inputs can be explicit and its result can be tested without a running viewer.

## How to add a relation rule

Add one row to `catalog/relations.tsv`, seven tab-separated columns: `relation`, source kind, source path, target kind, target path, relation label, scope. The loader validates kind, operation and scope at catalog generation time and reports file, line and column. A row that duplicates a Rust `relation_rows!` rule fails instead of merging silently. Regenerate the catalog; do not edit `catalog/relations.generated.tsv`.
