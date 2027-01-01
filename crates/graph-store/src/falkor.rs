mod endpoint;
pub mod inspect;
mod isolated;
use crate::cypher::Direction;
use crate::{
    EdgeKey, EdgeRow, GraphBackend, GraphError, GraphLimits, GraphNeighborhood, MAX_QUERY_BYTES,
    NodeKey, NodeRow, PathResult, cypher, response, traversal,
};
use std::time::Duration;
use tokio::sync::{Mutex, Semaphore, SemaphorePermit};
use tokio::time::{Instant, timeout_at};

impl From<redis::RedisError> for GraphError {
    fn from(error: redis::RedisError) -> Self {
        let mut message = if error.is_connection_refusal() {
            format!("connection refused: {error}")
        } else if error.is_connection_dropped() {
            format!("connection reset: {error}")
        } else {
            error.to_string()
        };
        if let Some((boundary, _)) = message.char_indices().nth(1_024) {
            message.truncate(boundary);
        }
        if error.is_io_error() || error.is_connection_dropped() || error.is_timeout() {
            Self::Transport(message)
        } else {
            Self::Command(message)
        }
    }
}

pub struct FalkorDb {
    client: redis::Client,
    graph: String,
    requests: Semaphore,
    endpoint: String,

    session: Mutex<Option<crate::fence::Session>>,
}

pub(crate) struct ReadSession<'a> {
    graph: &'a str,
    connection: redis::aio::MultiplexedConnection,
    _permit: SemaphorePermit<'a>,
    deadline: Instant,
}

impl FalkorDb {
    pub fn connect(endpoint: &str, graph: &str) -> Result<Self, GraphError> {
        if graph.is_empty() || graph.len() > 128 || graph.chars().any(char::is_control) {
            return Err(GraphError::GraphName);
        }
        let (client, resolved_endpoint) = endpoint::connect(endpoint)?;
        Ok(Self {
            client,
            graph: graph.to_owned(),
            requests: Semaphore::new(16),
            endpoint: resolved_endpoint,
            session: Mutex::new(None),
        })
    }

    pub async fn neighbors_with_tags(
        &self,
        key: &NodeKey,
        limits: GraphLimits,
        tag_limit: u16,
    ) -> Result<(GraphNeighborhood, crate::TagAffiliations), GraphError> {
        let tags = crate::tags::TagRead::new(key, tag_limit)?;
        let mut session = self.read_session().await?;
        let neighborhood =
            traversal::read_in_session::<true>(&mut session, key, &limits, Direction::Both).await?;
        Ok((neighborhood, tags.execute(&mut session).await?))
    }

    pub(crate) async fn request(&self, query: &str) -> Result<redis::Value, GraphError> {
        let deadline = deadline_after(Duration::from_secs(10))?;
        self.request_before(query, deadline).await
    }

    pub(crate) async fn request_before(
        &self,
        query: &str,
        deadline: Instant,
    ) -> Result<redis::Value, GraphError> {
        if query.len() > MAX_QUERY_BYTES {
            return Err(GraphError::QueryTooLarge);
        }
        let resolved_deadline = deadline.min(deadline_after(Duration::from_secs(10))?);
        timeout_at(resolved_deadline, self.execute(query, resolved_deadline))
            .await
            .map_err(|_| GraphError::Timeout)?
    }

    pub(crate) async fn read_session(&self) -> Result<ReadSession<'_>, GraphError> {
        let deadline = Instant::now()
            .checked_add(Duration::from_secs(10))
            .ok_or(GraphError::Timeout)?;
        timeout_at(deadline, async {
            let permit = self
                .requests
                .acquire()
                .await
                .map_err(|_| GraphError::AdmissionClosed)?;
            let connection = self
                .client
                .get_multiplexed_async_connection_with_config(
                    &redis::AsyncConnectionConfig::new().set_response_timeout(None),
                )
                .await?;
            Ok(ReadSession {
                graph: &self.graph,
                connection,
                _permit: permit,
                deadline,
            })
        })
        .await
        .map_err(|_| GraphError::Timeout)?
    }

    pub(crate) async fn read_request(&self, query: &str) -> Result<redis::Value, GraphError> {
        if query.len() > MAX_QUERY_BYTES {
            return Err(GraphError::QueryTooLarge);
        }
        self.read_session().await?.request(query).await
    }

    async fn execute(&self, query: &str, deadline: Instant) -> Result<redis::Value, GraphError> {
        let _permit = self
            .requests
            .acquire()
            .await
            .map_err(|_| GraphError::AdmissionClosed)?;
        let mut slot = self.session.lock().await;
        server_timeout_ms(deadline, Instant::now())?;
        let mut session = slot.take().ok_or(GraphError::ProjectionNotClaimed)?;
        let result = session.request(&self.graph, query, deadline).await?;
        *slot = Some(session);
        Ok(result)
    }

    async fn neighborhood(
        &self,
        key: &NodeKey,
        limits: &GraphLimits,
        direction: Direction,
    ) -> Result<GraphNeighborhood, GraphError> {
        tokio::time::timeout(
            Duration::from_secs(10),
            traversal::read::<true>(self, key, limits, direction),
        )
        .await
        .map_err(|_| GraphError::Timeout)?
    }

    async fn apply_replacement(
        &self,
        key: &NodeKey,
        plan: cypher::Replacement<'_>,
    ) -> Result<(), GraphError> {
        let count = plan.count();
        let query = plan.finish()?;
        let reply = self.request(&query).await?;
        if response::replacement_owner(&reply, key)? != count {
            return Err(GraphError::Response);
        }
        Ok(())
    }
}

impl GraphBackend for FalkorDb {
    fn target_identity(&self) -> Option<(&str, &str)> {
        Some((&self.endpoint, &self.graph))
    }

    async fn claim_projection(&self, generation: i64) -> Result<(), GraphError> {
        if generation < 0 {
            return Err(GraphError::InvalidRow);
        }
        let deadline = deadline_after(Duration::from_secs(10))?;
        timeout_at(deadline, async {
            let _permit = self
                .requests
                .acquire()
                .await
                .map_err(|_| GraphError::AdmissionClosed)?;
            let mut slot = self.session.lock().await;
            let connection = self
                .client
                .get_multiplexed_async_connection_with_config(
                    &redis::AsyncConnectionConfig::new().set_response_timeout(None),
                )
                .await?;
            *slot = None;
            let mut session =
                crate::fence::Session::claim(connection, &self.graph, generation).await?;
            for query in [cypher::RESOURCE_INDEX, cypher::TAG_INDEX] {
                session.request(&self.graph, query, deadline).await?;
            }
            *slot = Some(session);
            Ok(())
        })
        .await
        .map_err(|_| GraphError::Timeout)?
    }

    async fn clear_tags(&self, key: &NodeKey) -> Result<(), GraphError> {
        crate::fence::clear_pages(self, &cypher::tags_exist(key)?, &cypher::clear_tags(key)?).await
    }

    async fn upsert_tag(&self, key: &NodeKey, tag: &crate::TagRow) -> Result<(), GraphError> {
        self.request(&cypher::tag(key, tag)?).await.map(|_| ())
    }

    async fn tag_affiliations(
        &self,
        key: &NodeKey,
        limit: u16,
    ) -> Result<crate::TagAffiliations, GraphError> {
        let tags = crate::tags::TagRead::new(key, limit)?;
        tags.execute(&mut self.read_session().await?).await
    }

    async fn try_create_isolated(&self, nodes: &[NodeRow]) -> Result<bool, GraphError> {
        self.create_new(nodes).await
    }

    async fn upsert_node(&self, row: &NodeRow) -> Result<(), GraphError> {
        self.request(&cypher::node(row)?).await.map(|_| ())
    }

    async fn delete_node(&self, key: &NodeKey) -> Result<(), GraphError> {
        self.request(&cypher::delete(key)?).await.map(|_| ())
    }

    async fn replace_edges(&self, key: &NodeKey, edges: &[EdgeRow]) -> Result<(), GraphError> {
        self.apply_replacement(key, cypher::Replacement::new(key).stage(edges)?)
            .await
    }

    async fn replace_edges_paged<Pages, E>(&self, key: &NodeKey, pages: Pages) -> Result<(), E>
    where
        Pages: futures_util::Stream<Item = Result<Vec<EdgeRow>, E>> + Send,
        E: From<GraphError> + Send,
    {
        use futures_util::TryStreamExt;
        let plan = pages
            .try_fold(cypher::Replacement::new(key), |plan, page| {
                std::future::ready(plan.stage(&page).map_err(E::from))
            })
            .await?;
        self.apply_replacement(key, plan).await.map_err(E::from)
    }

    async fn clear(&self) -> Result<(), GraphError> {
        crate::fence::clear_pages(self, cypher::has_nodes(), cypher::clear_page()).await
    }

    async fn neighbors(
        &self,
        key: &NodeKey,
        limits: GraphLimits,
    ) -> Result<GraphNeighborhood, GraphError> {
        self.neighborhood(key, &limits, Direction::Both).await
    }

    async fn path(
        &self,
        from: &NodeKey,
        to: &NodeKey,
        limits: GraphLimits,
    ) -> Result<PathResult, GraphError> {
        if from == to {
            return Ok(PathResult::SameNode);
        }
        let neighborhood = self.neighbors(from, limits).await?;
        traversal::shortest(&neighborhood, from, to, limits)
    }

    async fn blast_radius(
        &self,
        key: &NodeKey,
        limits: GraphLimits,
    ) -> Result<GraphNeighborhood, GraphError> {
        self.neighborhood(key, &limits, Direction::Incoming).await
    }

    async fn node_keys(
        &self,
        after: Option<&NodeKey>,
        limit: u16,
    ) -> Result<Vec<NodeKey>, GraphError> {
        let value = self.read_request(&cypher::node_keys(after, limit)?).await?;
        response::nodes(&value, usize::from(limit))
    }

    async fn edge_keys(
        &self,
        after: Option<&EdgeKey>,
        limit: u16,
    ) -> Result<Vec<EdgeKey>, GraphError> {
        let value = self.read_request(&cypher::edge_keys(after, limit)?).await?;
        response::edges(&value, usize::from(limit))
    }
}

#[cfg(test)]
mod tests;

impl ReadSession<'_> {
    pub(crate) async fn request(&mut self, query: &str) -> Result<redis::Value, GraphError> {
        if query.len() > MAX_QUERY_BYTES {
            return Err(GraphError::QueryTooLarge);
        }
        let timeout_ms = server_timeout_ms(self.deadline, Instant::now())?;
        timeout_at(self.deadline, async {
            match redis::cmd(cypher::READ_COMMAND)
                .arg(self.graph)
                .arg(query)
                .arg("TIMEOUT")
                .arg(timeout_ms)
                .query_async(&mut self.connection)
                .await
            {
                Ok(value) => Ok(value),
                Err(error) if is_query_timeout(&error) => Err(GraphError::Timeout),
                Err(error) => Err(error.into()),
            }
        })
        .await
        .map_err(|_| GraphError::Timeout)?
    }
}

pub(crate) fn is_query_timeout(error: &redis::RedisError) -> bool {
    matches!(
        (error.code(), error.detail()),
        (Some("ERR"), Some("Query timed out")) | (Some("Query"), Some("timed out"))
    )
}

pub(crate) fn deadline_after(duration: Duration) -> Result<Instant, GraphError> {
    Instant::now()
        .checked_add(duration)
        .ok_or(GraphError::Timeout)
}

pub(crate) fn server_timeout_ms(deadline: Instant, now: Instant) -> Result<u32, GraphError> {
    let remaining = deadline.saturating_duration_since(now).as_millis();
    match u32::try_from(remaining) {
        Ok(0) | Err(_) => Err(GraphError::Timeout),
        Ok(timeout_ms) => Ok(timeout_ms),
    }
}
