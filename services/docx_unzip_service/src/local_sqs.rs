//! Feeds the handler from a queue of S3 notifications, for a stack without
//! Lambda.

use std::time::Duration;

use anyhow::Context as _;
use aws_lambda_events::event::s3::S3Event;
use lambda_runtime::{LambdaEvent, tracing};
use rox_env_var::env_vars;
use sqs_worker::SQSWorker;

use crate::{context::Context, handler::handler};

/// How long the worker waits after a failed receive before it tries again.
const RECEIVE_RETRY_DELAY: Duration = Duration::from_secs(5);

/// A message still here after this many receives ended the process each time.
const MAX_RECEIVES: u32 = 3;

env_vars! {
    struct DocxUploadQueueUrl;
}

/// Processes upload notifications one at a time until the process ends.
pub async fn run_local_sqs_worker(context: Context) -> anyhow::Result<()> {
    let queue_url = DocxUploadQueueUrl::new()
        .context("DOCX_UPLOAD_QUEUE_URL must be provided")?
        .to_string();
    let sqs_client = aws_sdk_sqs::Client::new(&rox_aws_config::get_macro_aws_config().await);
    let worker = SQSWorker::new(sqs_client, queue_url, 1, 20);
    tracing::info!("docx upload worker started");

    loop {
        let messages = match worker.receive_messages().await {
            Ok(messages) => messages,
            Err(error) => {
                tracing::warn!(error=?error, "failed to poll the docx upload queue");
                tokio::time::sleep(RECEIVE_RETRY_DELAY).await;
                continue;
            }
        };

        for message in messages {
            // As in production, the handler logs a failure and tells the upload
            // job, so the message is done either way. After a short outage the
            // document stays pending until its object is written again.
            if sqs_worker::receive_count(&message).is_some_and(|count| count > MAX_RECEIVES) {
                tracing::error!("giving up on a docx upload that keeps ending the worker");
            } else if let Some(event) = parse_event(message.body.as_deref()) {
                let event = LambdaEvent::new(event, lambda_runtime::Context::default());
                if let Err(error) = handler(context.clone(), event).await {
                    tracing::error!(error=?error, "failed to process a docx upload");
                }
            }
            if let Err(error) = worker.cleanup_message(&message).await {
                tracing::error!(error=?error, "failed to delete a docx upload message");
            }
        }
    }
}

/// The notification in a message, or `None` when it holds something else.
fn parse_event(body: Option<&str>) -> Option<S3Event> {
    serde_json::from_str(body?)
        .inspect_err(
            |error| tracing::warn!(error=?error, "discarding a malformed docx upload message"),
        )
        .ok()
}

#[cfg(test)]
mod test;
