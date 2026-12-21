//! Content-addressed S3 outbound adapter for [`kb_core::ports::KbBlobStore`].

use anyhow::Context as _;
use aws_sdk_s3::{self as s3, primitives::ByteStream};
use kb_core::{models::KbError, ports::KbBlobStore};

/// Content-addressed S3 / object-storage implementation of [`KbBlobStore`].
#[derive(Clone, Debug)]
pub struct S3KbBlobStore {
    client: s3::Client,
    bucket: String,
}

impl S3KbBlobStore {
    /// Construct a new content-addressed S3 blob store writing into `bucket`.
    pub fn new(client: s3::Client, bucket: String) -> Self {
        Self { client, bucket }
    }
}

impl KbBlobStore for S3KbBlobStore {
    #[tracing::instrument(name = "kb.blob.put", skip_all, fields(key = %key, bytes = bytes.len()), err)]
    async fn put_blob(&self, key: &str, content_type: &str, bytes: Vec<u8>) -> Result<(), KbError> {
        // Content-addressed deduplication (`kb/blobs/<sha256>`): skip re-upload if object exists.
        match self
            .client
            .head_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
        {
            Ok(_) => return Ok(()),
            Err(err) => {
                let not_found = err.as_service_error().is_some_and(|se| se.is_not_found())
                    || err
                        .raw_response()
                        .is_some_and(|resp| resp.status().as_u16() == 404);
                if !not_found {
                    return Err(KbError::Internal(
                        anyhow::Error::new(err)
                            .context(format!("failed to check S3 KB blob {key}")),
                    ));
                }
            }
        }

        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .content_type(content_type)
            .body(ByteStream::from(bytes))
            .send()
            .await
            .with_context(|| format!("failed to upload KB blob {key} to bucket {}", self.bucket))
            .map_err(KbError::Internal)?;

        Ok(())
    }

    #[tracing::instrument(name = "kb.blob.get", skip_all, fields(key = %key), err)]
    async fn get_blob(&self, key: &str) -> Result<Option<Vec<u8>>, KbError> {
        let resp = match self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
        {
            Ok(resp) => resp,
            Err(err) => {
                let not_found = err.as_service_error().is_some_and(|se| se.is_no_such_key())
                    || err
                        .raw_response()
                        .is_some_and(|resp| resp.status().as_u16() == 404);
                if not_found {
                    return Ok(None);
                }
                return Err(KbError::Internal(
                    anyhow::Error::new(err).context(format!("failed to fetch S3 KB blob {key}")),
                ));
            }
        };

        let collected = resp
            .body
            .collect()
            .await
            .with_context(|| format!("failed to read S3 KB blob stream {key}"))
            .map_err(KbError::Internal)?;

        Ok(Some(collected.into_bytes().to_vec()))
    }
}
