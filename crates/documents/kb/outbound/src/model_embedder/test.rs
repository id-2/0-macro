use std::borrow::Cow;

use embedding::{Embeddable, EmbeddingModel, LabeledEmbedding};
use kb_core::{
    models::{KB_EMBEDDING_DIMS, KbError},
    ports::KbEmbedder,
};

use super::ModelKbEmbedder;

/// Embeds every field as a constant vector whose first component is the field's length.
struct LengthModel;

impl EmbeddingModel<KB_EMBEDDING_DIMS> for LengthModel {
    async fn embed(
        &self,
        content: &(dyn Embeddable + Sync),
    ) -> anyhow::Result<Vec<LabeledEmbedding<'static, KB_EMBEDDING_DIMS>>> {
        Ok(content
            .embedding_content()
            .into_iter()
            .map(|(search_key, text)| {
                let mut embedding = [0.5_f32; KB_EMBEDDING_DIMS];
                embedding[0] = text.len() as f32;
                LabeledEmbedding {
                    search_key,
                    content: Cow::Owned(text.into_owned()),
                    embedding,
                }
            })
            .collect())
    }
}

struct FailingModel;

impl EmbeddingModel<KB_EMBEDDING_DIMS> for FailingModel {
    async fn embed(
        &self,
        _content: &(dyn Embeddable + Sync),
    ) -> anyhow::Result<Vec<LabeledEmbedding<'static, KB_EMBEDDING_DIMS>>> {
        anyhow::bail!("provider unavailable")
    }
}

struct HangingModel;

impl EmbeddingModel<KB_EMBEDDING_DIMS> for HangingModel {
    async fn embed(
        &self,
        _content: &(dyn Embeddable + Sync),
    ) -> anyhow::Result<Vec<LabeledEmbedding<'static, KB_EMBEDDING_DIMS>>> {
        std::future::pending().await
    }
}

#[tokio::test]
async fn returns_the_models_full_dimension_vector_for_the_input() {
    let vector = ModelKbEmbedder::new(LengthModel)
        .embed("quarterly report")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(vector.len(), KB_EMBEDDING_DIMS);
    assert_eq!(vector[0], "quarterly report".len() as f32);
}

#[tokio::test]
async fn surfaces_provider_failures_as_internal_errors() {
    let err = ModelKbEmbedder::new(FailingModel)
        .embed("anything")
        .await
        .unwrap_err();

    assert!(matches!(err, KbError::Internal(_)));
}

#[tokio::test(start_paused = true)]
async fn gives_up_on_a_provider_that_never_answers() {
    let err = ModelKbEmbedder::new(HangingModel)
        .embed("anything")
        .await
        .unwrap_err();

    assert!(matches!(err, KbError::Internal(_)));
}
