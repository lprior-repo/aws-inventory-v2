use crate::inventory::postgres::commit::keys::Keys;
use crate::inventory::{StoreError, TagObservation};
use sqlx::{Postgres, Transaction};

pub(super) async fn replace(
    tx: &mut Transaction<'_, Postgres>,
    tags: &[&TagObservation],
    existing: bool,
) -> Result<(), StoreError> {
    if tags.is_empty() {
        return Ok(());
    }
    let count = tag_count(tags)?;
    if existing && count != 0 {
        return update(tx, tags, count).await;
    }
    if existing {
        let keys = Keys::new(tags.iter().map(|tags| tags.resource()));
        let delete = "DELETE FROM inventory.tags t USING UNNEST($1::text[],$2::text[],$3::text[],$4::text[]) u(a,r,k,id) WHERE t.account=u.a AND t.region=u.r AND t.kind=u.k AND t.id=u.id";
        sqlx::query(delete)
            .bind(&keys.accounts)
            .bind(&keys.regions)
            .bind(&keys.kinds)
            .bind(&keys.ids)
            .execute(&mut **tx)
            .await?;
    }
    if count != 0 {
        let insert_sql = "INSERT INTO inventory.tags(account,region,kind,id,tag_key,tag_value) SELECT * FROM UNNEST($1::text[],$2::text[],$3::text[],$4::text[],$5::text[],$6::text[])";
        let arrays = input_arrays(tags, count);
        sqlx::query(insert_sql)
            .bind(&arrays.keys.accounts)
            .bind(&arrays.keys.regions)
            .bind(&arrays.keys.kinds)
            .bind(&arrays.keys.ids)
            .bind(&arrays.tag_keys)
            .bind(&arrays.tag_values)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

// Owners are bound separately so a complete-empty observation still clears
// its own keys in a mixed page. Both writes use the same snapshot, and their
// key sets are disjoint. Skip unchanged pairs before ON CONFLICT to avoid
// even a tuple lock (and its WAL record) for every retained tag.
const UPDATE: &str = "
WITH owners AS (
    SELECT * FROM UNNEST($1::text[], $2::text[], $3::text[], $4::text[])
        u(account,region,kind,id)
), incoming AS MATERIALIZED (
    SELECT * FROM UNNEST($5::text[], $6::text[], $7::text[], $8::text[], $9::text[], $10::text[])
        u(account,region,kind,id,tag_key,tag_value)
), removed AS (
    DELETE FROM tags t USING owners o
    WHERE (t.account,t.region,t.kind,t.id)=(o.account,o.region,o.kind,o.id)
    AND NOT EXISTS (
        SELECT 1 FROM incoming i
        WHERE (i.account,i.region,i.kind,i.id,i.tag_key)=(t.account,t.region,t.kind,t.id,t.tag_key)
    )
)
INSERT INTO tags(account,region,kind,id,tag_key,tag_value)
SELECT i.* FROM incoming i LEFT JOIN tags t USING(account,region,kind,id,tag_key)
WHERE t.tag_value IS DISTINCT FROM i.tag_value
ON CONFLICT(account,region,kind,id,tag_key) DO UPDATE SET tag_value=EXCLUDED.tag_value";

async fn update(
    tx: &mut Transaction<'_, Postgres>,
    tags: &[&TagObservation],
    count: usize,
) -> Result<(), StoreError> {
    let owners = Keys::new(tags.iter().map(|tag| tag.resource()));
    let input = input_arrays(tags, count);
    sqlx::query(UPDATE)
        .bind(owners.accounts)
        .bind(owners.regions)
        .bind(owners.kinds)
        .bind(owners.ids)
        .bind(input.keys.accounts)
        .bind(input.keys.regions)
        .bind(input.keys.kinds)
        .bind(input.keys.ids)
        .bind(input.tag_keys)
        .bind(input.tag_values)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

fn tag_count(tags: &[&TagObservation]) -> Result<usize, StoreError> {
    let capacity = tags.iter().try_fold(0_usize, |count, tags| {
        count
            .checked_add(tags.tags().len())
            .ok_or(StoreError::Invalid("tag count overflow"))
    })?;
    Ok(capacity)
}

struct InputArrays<'a> {
    keys: Keys<'a>,
    tag_keys: Vec<&'a str>,
    tag_values: Vec<&'a str>,
}

fn input_arrays<'a>(tags: &[&'a TagObservation], capacity: usize) -> InputArrays<'a> {
    let mut keys = Keys {
        accounts: Vec::with_capacity(capacity),
        regions: Vec::with_capacity(capacity),
        kinds: Vec::with_capacity(capacity),
        ids: Vec::with_capacity(capacity),
    };
    let mut tag_keys = Vec::with_capacity(capacity);
    let mut tag_values = Vec::with_capacity(capacity);
    for observation in tags {
        let resource = observation.resource();
        for tag in observation.tags() {
            keys.accounts.push(resource.account.as_str());
            keys.regions.push(resource.region.as_str());
            keys.kinds.push(resource.kind.as_str());
            keys.ids.push(resource.id.as_str());
            tag_keys.push(tag.key());
            tag_values.push(tag.value());
        }
    }
    InputArrays {
        keys,
        tag_keys,
        tag_values,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::{
        AccountId, Kind, Region, ResourceId, ResourceKey, Tag, TagCoverage, TagObservation,
    };

    #[test]
    fn flattened_tag_arrays_keep_resource_and_sorted_tag_alignment()
    -> Result<(), Box<dyn std::error::Error>> {
        let account = AccountId::parse("123456789012")?;
        let kind = Kind::parse("aws::svc::Resource")?;
        let first = ResourceKey {
            account: account.clone(),
            region: Region::Global,
            kind: kind.clone(),
            id: ResourceId::parse("one")?,
        };
        let second = ResourceKey {
            account: account.clone(),
            region: Region::Global,
            kind,
            id: ResourceId::parse("two")?,
        };
        let first = TagObservation::new(
            first,
            TagCoverage::Complete,
            vec![Tag::new("z", "last")?, Tag::new("a", "first")?],
        )?;
        let second = TagObservation::new(
            second,
            TagCoverage::Complete,
            vec![Tag::new("only", "second")?],
        )?;
        let observations = [&first, &second];
        let arrays = input_arrays(&observations, 3);
        assert_eq!(arrays.keys.ids, vec!["one", "one", "two"]);
        assert_eq!(arrays.tag_keys, vec!["a", "z", "only"]);
        assert_eq!(arrays.tag_values, vec!["first", "last", "second"]);
        Ok(())
    }
}
