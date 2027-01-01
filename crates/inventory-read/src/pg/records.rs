#[cfg(test)]
use super::probes;
use super::{BTreeMap, PgRow, Row, Snapshot, StoreError, TryStreamExt, queries, stream};

#[derive(Clone, Copy)]
pub(super) enum Fields {
    Record,
    Length,
}

impl Fields {
    const fn projection(self) -> &'static str {
        match self {
            Self::Record => "k.record",
            Self::Length => "octet_length(k.record)::bigint AS record_bytes",
        }
    }
}

pub(super) async fn read(
    snapshot: &mut Snapshot,
    rows: &[PgRow],
    fields: Fields,
) -> Result<Vec<Option<PgRow>>, StoreError> {
    let groups = rows.iter().enumerate().try_fold(
        BTreeMap::<&str, Vec<(usize, &PgRow)>>::new(),
        |mut groups, (index, row)| {
            groups
                .entry(row.try_get("kind")?)
                .or_default()
                .push((index, row));
            Ok::<_, StoreError>(groups)
        },
    )?;
    let details: Vec<Option<PgRow>> = std::iter::repeat_with(|| None).take(rows.len()).collect();
    stream::iter(groups.into_iter().map(Ok))
        .try_fold(
            (snapshot, details),
            |(item_snapshot, mut item_details), (kind, item_rows)| async move {
                let payloads = fetch_details(item_snapshot, kind, &item_rows, fields).await?;
                payloads.into_iter().try_for_each(|row| {
                    let index = usize::try_from(row.try_get::<i64, _>("row_index")?)
                        .map_err(|_| StoreError::StoredRow)?;
                    let slot = item_details.get_mut(index).ok_or(StoreError::StoredRow)?;
                    if slot.replace(row).is_some() {
                        return Err(StoreError::StoredRow);
                    }
                    Ok(())
                })?;
                Ok::<_, StoreError>((item_snapshot, item_details))
            },
        )
        .await
        .map(|(_, item_details)| item_details)
}

async fn fetch_details(
    snapshot: &mut Snapshot,
    kind: &str,
    rows: &[(usize, &PgRow)],
    fields: Fields,
) -> Result<Vec<PgRow>, StoreError> {
    let table = queries::table_for(snapshot, kind).await?;
    let statement = format!(
        "SELECT p.row_index,{},k.content_hash FROM inventory.\"{}\" k JOIN unnest($1::text[],$2::text[],$3::text[],$4::bigint[]) AS p(account,region,id,row_index) USING(account,region,id)",
        fields.projection(),
        table.as_str()
    );
    let accounts = rows
        .iter()
        .map(|(_, row)| row.try_get::<&str, _>("account"))
        .collect::<Result<Vec<_>, _>>()?;
    let regions = rows
        .iter()
        .map(|(_, row)| row.try_get::<&str, _>("region"))
        .collect::<Result<Vec<_>, _>>()?;
    let ids = rows
        .iter()
        .map(|(_, row)| row.try_get::<&str, _>("id"))
        .collect::<Result<Vec<_>, _>>()?;
    let indices = rows
        .iter()
        .map(|(index, _)| i64::try_from(*index).map_err(|_| StoreError::StoredRow))
        .collect::<Result<Vec<_>, _>>()?;
    #[cfg(test)]
    probes::query();
    Ok(sqlx::query(sqlx::AssertSqlSafe(statement.as_str()))
        .bind(accounts)
        .bind(regions)
        .bind(ids)
        .bind(indices)
        .fetch_all(&mut *snapshot.tx)
        .await?)
}
