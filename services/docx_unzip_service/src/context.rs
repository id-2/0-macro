use std::sync::Arc;

use anyhow::Context as _;
use bots_outbound::pg_bots_repo::PgBotsRepo;
use documents_outbound::pg_document_repo::PgDocumentRepo;
use entity_registry_core::OwnerGrantPolicy;
use entity_registry_db_utils::OwnedEntityRegistrar;
use lambda_runtime::tracing;
use rox_sha_count_client::Redis;
use sqlx::postgres::PgPoolOptions;

use crate::config::Config;

/// What processing an upload needs.
#[derive(Clone)]
pub struct Context {
    pub db: sqlx::Pool<sqlx::Postgres>,
    pub documents: Arc<PgDocumentRepo<PgBotsRepo>>,
    pub s3_client: Arc<s3_client::S3>,
    pub lambda_client: Arc<lambda_client::Lambda>,
    pub redis_client: Arc<Redis>,
    pub sqs_client: Arc<sqs_client::SQS>,
    pub config: Config,
}

impl Context {
    /// Builds the context both entry points share from environment variables.
    pub async fn from_env() -> anyhow::Result<Self> {
        let config = Config::from_env().context("all necessary env vars should be available")?;

        tracing::trace!("initialized config");

        let db = PgPoolOptions::new()
            .min_connections(1)
            .max_connections(3)
            .connect(&config.database_url)
            .await
            .context("could not connect to db")?;

        tracing::trace!("initialized db connection");

        let aws_config = rox_aws_config::get_macro_aws_config().await;

        let s3_client = s3_client::S3::new(rox_aws_config::s3_client().await);
        tracing::trace!("initialized s3 client");

        let lambda_client = lambda_client::Lambda::new(aws_sdk_lambda::Client::new(
            &rox_aws_config::lambda_config().await,
        ));
        tracing::trace!("initialized lambda client");

        let convert_queue = rox_queues::ConvertQueue::new();
        let sqs_client = sqs_client::SQS::new(aws_sdk_sqs::Client::new(&aws_config))
            .convert_queue(&convert_queue);
        tracing::trace!("initialized sqs client");

        let redis_client = redis::Client::open(config.redis_uri.clone())
            .map_err(|e| anyhow::Error::msg(format!("unable to connect to redis {:?}", e)))
            .context("could not connect to redis client")?;
        if let Err(e) = redis_client.get_connection() {
            tracing::error!(error=?e, "unable to connect to redis");
            return Err(e.into());
        }
        let redis_client = Redis::new(redis_client);

        let registrar =
            OwnedEntityRegistrar::new(OwnerGrantPolicy::new(PgBotsRepo::new(db.clone())));
        let documents = PgDocumentRepo::new(db.clone(), registrar);

        Ok(Context {
            db,
            documents: Arc::new(documents),
            s3_client: Arc::new(s3_client),
            lambda_client: Arc::new(lambda_client),
            redis_client: Arc::new(redis_client),
            sqs_client: Arc::new(sqs_client),
            config,
        })
    }
}
