//! Delete-by-query requests, read in full.

use crate::{
    Result,
    error::{OpensearchClientError, OpensearchOperation},
};

/// The most documents one request deletes. OpenSearch 3.5 adds a couple of
/// `TASK_RESOURCE_USAGE` response headers for every 1,000 documents a request
/// goes through, and the HTTP client refuses a response with over 100 headers
/// although the server has deleted by then, so a larger delete takes several
/// requests.
const MAX_DOCS_PER_REQUEST: u32 = 10_000;

/// What a delete does when its index does not exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MissingIndex {
    Fail,
    /// There is nothing to delete.
    Ignore,
}

/// Delete what `query` matches in `index`, refreshing it before and after.
/// The delete searches only refreshed documents, so the refresh before lets it
/// reach documents written a moment ago. Fails as [`delete_refreshed`] does.
pub(crate) async fn delete_matching(
    client: &opensearch::OpenSearch,
    index: &str,
    query: serde_json::Value,
    operation: OpensearchOperation,
) -> Result<()> {
    let refreshed = client
        .indices()
        .refresh(opensearch::indices::IndicesRefreshParts::Index(&[index]))
        .send()
        .await
        .map_err(|err| OpensearchClientError::request_failed(operation, &err))?;
    if !refreshed.status_code().is_success() {
        let body = refreshed
            .text()
            .await
            .map_err(|err| OpensearchClientError::deserialization_failed(operation, &err))?;
        return Err(OpensearchClientError::Unknown {
            details: body,
            operation,
        });
    }

    delete_refreshed(client, index, query, operation, MissingIndex::Fail).await
}

/// Delete what `query` matches among the refreshed documents of `index`,
/// refreshing it after. A request that OpenSearch answered with an error,
/// per-document failures, a timeout or a cancellation fails, since it may have
/// deleted only part of what matched.
///
/// A large delete takes several requests, each searching again, so `query`
/// must still match a document once others it matched are gone: delete what a
/// `has_parent` finds before the parents it is found by.
#[tracing::instrument(
    skip(client, query),
    fields(requests = tracing::field::Empty, deleted = tracing::field::Empty)
)]
pub(crate) async fn delete_refreshed(
    client: &opensearch::OpenSearch,
    index: &str,
    query: serde_json::Value,
    operation: OpensearchOperation,
    missing_index: MissingIndex,
) -> Result<()> {
    let body = serde_json::json!({ "query": query });
    let mut requests: u64 = 0;
    let mut deleted: u64 = 0;
    let outcome = loop {
        requests += 1;
        match delete_round(client, index, &body, operation, missing_index).await {
            Ok(round) => {
                deleted += round;
                if round < u64::from(MAX_DOCS_PER_REQUEST) {
                    break Ok(());
                }
            }
            Err(error) => break Err(error),
        }
    };
    // Recorded on a failure too: earlier requests have deleted by then.
    let span = tracing::Span::current();
    span.record("requests", requests);
    span.record("deleted", deleted);
    outcome
}

/// Delete up to [`MAX_DOCS_PER_REQUEST`] matches, returning how many it deleted.
async fn delete_round(
    client: &opensearch::OpenSearch,
    index: &str,
    body: &serde_json::Value,
    operation: OpensearchOperation,
    missing_index: MissingIndex,
) -> Result<u64> {
    let response = client
        .delete_by_query(opensearch::DeleteByQueryParts::Index(&[index]))
        .body(body)
        .ignore_unavailable(missing_index == MissingIndex::Ignore)
        .max_docs(i64::from(MAX_DOCS_PER_REQUEST))
        // The next request's search, and the caller's, must not find what this
        // one deleted.
        .refresh(true)
        .send()
        .await
        .map_err(|err| OpensearchClientError::request_failed(operation, &err))?;

    let status = response.status_code();
    let body = response
        .text()
        .await
        .map_err(|err| OpensearchClientError::deserialization_failed(operation, &err))?;
    if !status.is_success() {
        tracing::error!(status_code = ?status, body = ?body, index, "error deleting by query");
        return Err(OpensearchClientError::Unknown {
            details: body,
            operation,
        });
    }
    let round = super::email::parse_deleted_by_query(&body, operation)?;
    if serde_json::from_str::<serde_json::Value>(&body).is_ok_and(|answer| {
        answer["timed_out"].as_bool() == Some(true)
            || answer["canceled"]
                .as_str()
                .is_some_and(|reason| !reason.is_empty())
    }) {
        return Err(OpensearchClientError::Unknown {
            details: body,
            operation,
        });
    }
    Ok(round.deleted)
}

#[cfg(test)]
mod test;
