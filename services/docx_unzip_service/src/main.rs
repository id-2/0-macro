#![recursion_limit = "256"]

use docx_unzip_handler::{context::Context, handler::handler};
use lambda_runtime::{
    Error, LambdaEvent, run, service_fn,
    tracing::{self},
};
use rox_entrypoint::RoxEntrypoint;

use aws_lambda_events::event::s3::S3Event;

#[tokio::main]
async fn main() -> Result<(), Error> {
    RoxEntrypoint::default().init();

    tracing::trace!("initiating lambda");

    let context = Context::from_env().await?;

    let func = service_fn(move |event: LambdaEvent<S3Event>| {
        let context = context.clone();

        async move { handler(context, event).await }
    });

    run(func).await
}
