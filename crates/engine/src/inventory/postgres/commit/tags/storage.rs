use crate::inventory::postgres::commit::keys::Keys;
use crate::inventory::{StoreError, TagObservation};
use sqlx::{Postgres, QueryBuilder, Transaction};

pub(super) async fn replace(
    tx: &mut Transaction<'_, Postgres>,
    tags: &[&TagObservation],
) -> Result<(), StoreError> {
    if tags.is_empty() {
        return Ok(());
    }
    let count = tag_count(tags)?;
    let keys = Keys::new(tags.iter().map(|tags| tags.resource()));
    let mut delete = QueryBuilder::new("DELETE FROM tags t USING ");
    keys.bind(&mut delete);
    delete.push(" u(a,r,k,id) WHERE t.account=u.a AND t.region=u.r AND t.kind=u.k AND t.id=u.id");
    delete.build().execute(&mut **tx).await?;
    if count != 0 {
        insert(tags, count).build().execute(&mut **tx).await?;
    }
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

fn insert(tags: &[&TagObservation], capacity: usize) -> QueryBuilder<Postgres> {
    let arrays = input_arrays(tags, capacity);
    let mut query = QueryBuilder::new(
        "INSERT INTO tags(account,region,kind,id,tag_key,tag_value) SELECT * FROM UNNEST(",
    );
    arrays.keys.bind_arrays(&mut query);
    query
        .push(",")
        .push_bind(arrays.tag_keys)
        .push("::text[],")
        .push_bind(arrays.tag_values)
        .push("::text[])");
    query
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
