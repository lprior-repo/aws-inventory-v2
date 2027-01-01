use crate::falkor::ReadSession;
use crate::{GraphError, NodeKey, cypher, response};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagRow {
    pub identity: [u8; 32],
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopedTag {
    pub account: String,
    pub region: String,
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagAffiliation {
    pub tag: ScopedTag,
    pub provenance: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagAffiliations {
    pub affiliations: Vec<TagAffiliation>,
    pub truncated: bool,
}

pub(crate) struct TagRead<'a> {
    key: &'a NodeKey,
    limit: usize,
    query: String,
}

impl<'a> TagRead<'a> {
    pub(crate) fn new(key: &'a NodeKey, limit: u16) -> Result<Self, GraphError> {
        if limit == 0 || limit > 1000 {
            return Err(GraphError::Limits);
        }
        let converted_limit = usize::from(limit);
        let query = cypher::tag_affiliations(key, converted_limit.saturating_add(1))?;
        Ok(Self {
            key,
            limit: converted_limit,
            query,
        })
    }

    pub(crate) async fn execute(
        self,
        session: &mut ReadSession<'_>,
    ) -> Result<TagAffiliations, GraphError> {
        let value = session.request(&self.query).await?;
        let mut affiliations = response::rows(&value, self.limit.saturating_add(1))?
            .iter()
            .map(|row| parse(row, self.key))
            .collect::<Result<Vec<_>, _>>()?;
        let truncated = affiliations.len() > self.limit;
        affiliations.truncate(self.limit);
        Ok(TagAffiliations {
            affiliations,
            truncated,
        })
    }
}

fn parse(row: &redis::Value, key: &NodeKey) -> Result<TagAffiliation, GraphError> {
    let fields = response::fields(row, 5)?;
    let tag = ScopedTag {
        account: response::text(fields.first())?.to_owned(),
        region: response::text(fields.get(1))?.to_owned(),
        key: response::text(fields.get(2))?.to_owned(),
        value: response::text(fields.get(3))?.to_owned(),
    };
    let provenance = response::text(fields.get(4))?.to_owned();
    if tag.account != key.account.as_str()
        || tag.region != key.region.as_str()
        || provenance != "inventory.tags"
    {
        return Err(GraphError::Response);
    }
    Ok(TagAffiliation { tag, provenance })
}
