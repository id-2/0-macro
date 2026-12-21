use docx_unzip_handler::{context::Context, local_sqs::run_local_sqs_worker};
use rox_entrypoint::RoxEntrypoint;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    RoxEntrypoint::default().init();

    run_local_sqs_worker(Context::from_env().await?).await
}
