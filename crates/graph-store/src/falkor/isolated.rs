//! Atomic insert for a bounded set of previously unseen resources. Existing
//! nodes may have obsolete tags or edges, so they always use reconciliation.
use super::FalkorDb;
use crate::encoding::{Query, digest, hex, quote};
use crate::{GraphError, NodeRow, response};
use std::collections::BTreeSet;

impl FalkorDb {
    pub(super) async fn create_new(&self, nodes: &[NodeRow]) -> Result<bool, GraphError> {
        let (query, keys) = match create_query(nodes) {
            Ok(prepared) => prepared,
            // A row that cannot use this encoding must still go through
            // individual validation, preserving the valid prefix on error.
            Err(GraphError::InvalidRow | GraphError::QueryTooLarge) => return Ok(false),
            Err(error) => return Err(error),
        };
        let reply = self.request(&query).await?;
        verify_created(&reply, keys)
    }
}

fn create_query(nodes: &[NodeRow]) -> Result<(String, BTreeSet<String>), GraphError> {
    if nodes.is_empty() || nodes.len() > crate::MAX_ISOLATED_NODES {
        return Err(GraphError::Limits);
    }
    let mut keys = BTreeSet::new();
    let mut query = Query::new();
    query.push("CYPHER rows=[")?;
    for node in nodes {
        let key = digest(&node.key)?;
        if !keys.is_empty() {
            query.push(",")?;
        }
        query.push("{key:")?;
        query.push(&quote(&key)?)?;
        if !keys.insert(key) {
            return Err(GraphError::InvalidRow);
        }
        for (field, value) in [
            (",account:", node.key.account.as_str()),
            (",region:", node.key.region.as_str()),
            (",kind:", node.key.kind.as_str()),
            (",id:", node.key.id.as_str()),
            (",content_hash:", hex(&node.content_hash)?.as_str()),
        ] {
            query.push(field)?;
            query.push(&quote(value)?)?;
        }
        query.push(",name:")?;
        match &node.name {
            Some(name) => query.push(&quote(name)?)?,
            None => query.push("null")?,
        }
        query.push("}")?;
    }
    // Both the absence check and the writes run in one fenced GRAPH.QUERY.
    // CREATE is safe only with unique inputs and a zero count for all keys.
    query.push(
        "] UNWIND $rows AS row OPTIONAL MATCH (existing:Resource {key:row.key}) \
                WITH count(existing) AS hits WHERE hits=0 UNWIND $rows AS item \
                CREATE (n:Resource {key:item.key,account:item.account,region:item.region,\
                kind:item.kind,id:item.id,name:item.name,content_hash:item.content_hash}) \
                RETURN n.key",
    )?;
    Ok((query.finish(), keys))
}

fn verify_created(value: &redis::Value, mut keys: BTreeSet<String>) -> Result<bool, GraphError> {
    let rows = response::rows(value, keys.len())?;
    if rows.is_empty() {
        return Ok(false);
    }
    for row in rows {
        let key = response::text(response::fields(row, 1)?.first())?;
        if !keys.remove(key) {
            return Err(GraphError::Response);
        }
    }
    if !keys.is_empty() {
        return Err(GraphError::Response);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use redis::Value;

    fn reply(keys: &[&str]) -> Value {
        Value::Array(vec![
            Value::Nil,
            Value::Array(
                keys.iter()
                    .map(|key| Value::Array(vec![Value::BulkString(key.as_bytes().to_vec())]))
                    .collect(),
            ),
        ])
    }

    #[test]
    fn query_bounds_uniqueness_and_escaping() -> Result<(), Box<dyn std::error::Error>> {
        use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
        let node = |i: usize| -> Result<NodeRow, Box<dyn std::error::Error>> {
            Ok(NodeRow {
                key: crate::NodeKey {
                    account: AccountId::parse("123456789012")?,
                    region: Region::parse("us-east-1")?,
                    kind: Kind::parse("AWS::Example::Thing")?,
                    id: ResourceId::parse(&format!("node-{i}"))?,
                },
                name: Some("a'b".to_owned()),
                content_hash: [1; 32],
            })
        };
        assert!(matches!(create_query(&[]), Err(GraphError::Limits)));
        assert!(matches!(
            create_query(&[node(0)?, node(0)?]),
            Err(GraphError::InvalidRow)
        ));
        let mut nodes = (0..crate::MAX_ISOLATED_NODES)
            .map(node)
            .collect::<Result<Vec<_>, _>>()?;
        let (query, expected) = create_query(&nodes)?;
        assert_eq!(expected.len(), nodes.len());
        assert!(query.starts_with("CYPHER rows=[{key:"));
        assert_eq!(
            query.matches("},{key:").count(),
            nodes.len().saturating_sub(1)
        );
        assert!(query.contains("WHERE hits=0"));
        assert_eq!(query.matches(r"name:'a\'b'").count(), nodes.len());
        assert_eq!(query.matches("{key:'").count(), nodes.len());
        assert!(query.ends_with("RETURN n.key"));
        nodes.push(node(nodes.len())?);
        assert!(matches!(create_query(&nodes), Err(GraphError::Limits)));
        Ok(())
    }

    #[test]
    fn only_a_bijection_of_requested_keys_is_a_receipt() -> Result<(), GraphError> {
        let expected = BTreeSet::from(["a".to_owned(), "b".to_owned()]);
        assert!(!verify_created(&reply(&[]), expected.clone())?);
        for rows in [["a", "b"], ["b", "a"]] {
            assert!(verify_created(&reply(&rows), expected.clone())?);
        }
        for rows in [&["a"][..], &["a", "a"], &["b", "c"], &["a", "b", "c"]] {
            assert!(matches!(
                verify_created(&reply(rows), expected.clone()),
                Err(GraphError::Response)
            ));
        }
        assert!(matches!(
            verify_created(&Value::Nil, expected),
            Err(GraphError::Response)
        ));
        Ok(())
    }
}
