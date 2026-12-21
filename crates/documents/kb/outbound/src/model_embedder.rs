//! [`KbEmbedder`] adapter over the shared [`embedding::EmbeddingModel`] provider.

use std::{borrow::Cow, time::Duration};

use embedding::{Content, Embeddable, EmbeddingModel, SearchKey};
use kb_core::{
    models::{KB_EMBEDDING_DIMS, KbError},
    ports::KbEmbedder,
};

/// Upper bound on one embedding call, so a slow provider never stalls a save or a search;
/// the service falls back to lexical ranking when it elapses.
const EMBEDDING_TIMEOUT: Duration = Duration::from_secs(5);

/// The single embeddable field of a KB record or query.
const KB_SEARCH_KEY: SearchKey = "kb";

struct KbText<'a>(&'a str);

impl Embeddable for KbText<'_> {
    fn embedding_content<'a>(&'a self) -> Vec<(SearchKey, Content<'a>)> {
        vec![(KB_SEARCH_KEY, Cow::Borrowed(self.0))]
    }
}

/// Computes KB record and query embeddings with the workspace's
/// [`KB_EMBEDDING_DIMS`]-dimensional [`EmbeddingModel`].
pub struct ModelKbEmbedder<M> {
    model: M,
}

impl<M> ModelKbEmbedder<M> {
    /// Wrap `model`, e.g. `embedding::embedding_provider::openai::TextEmbedding3Small`.
    pub fn new(model: M) -> Self {
        Self { model }
    }
}

impl<M> KbEmbedder for ModelKbEmbedder<M>
where
    M: EmbeddingModel<KB_EMBEDDING_DIMS> + Send + Sync + 'static,
{
    #[tracing::instrument(name = "kb.embed", skip_all, fields(input_chars = input.len()), err)]
    async fn embed(&self, input: &str) -> Result<Option<Vec<f32>>, KbError> {
        let text = KbText(input);
        let labeled = tokio::time::timeout(EMBEDDING_TIMEOUT, self.model.embed(&text))
            .await
            .map_err(|_| KbError::Internal(anyhow::anyhow!("kb embedding timed out")))?
            .map_err(KbError::Internal)?;
        Ok(labeled
            .into_iter()
            .next()
            .map(|labeled| labeled.embedding.to_vec()))
    }
}

#[cfg(test)]
mod test;
