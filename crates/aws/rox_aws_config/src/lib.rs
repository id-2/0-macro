#![deny(missing_docs)]

//! This crate creates a standard way to make AWS configs.

pub use aws_config::SdkConfig;
use rox_env_var::maybe_env_var;

maybe_env_var! {
    #[derive(Clone)]
    pub struct LocalAwsUrl;
}

maybe_env_var! {
    /// Browser-facing LocalStack endpoint, including any reverse-proxy path prefix.
    #[derive(Clone)]
    pub struct LocalAwsPublicUrl;
}

maybe_env_var! {
    /// Optional object-storage endpoint. When set, [`s3_client`] uses this
    /// instead of [`LocalAwsUrl`], so file bytes can live elsewhere while
    /// queues stay on `LOCAL_AWS_URL`.
    #[derive(Clone)]
    pub struct LocalS3Url;
}

maybe_env_var! {
    /// Access key for the storage at [`LocalS3Url`]. Unset, the client signs
    /// with the SDK's published test key, so a stack reachable from outside
    /// must set this and [`LocalS3SecretAccessKey`].
    #[derive(Clone)]
    pub struct LocalS3AccessKeyId;
}

maybe_env_var! {
    /// Secret of [`LocalS3AccessKeyId`].
    #[derive(Clone)]
    pub struct LocalS3SecretAccessKey;
}

maybe_env_var! {
    /// Optional endpoint for Lambda invocations. A local stack has no Lambda,
    /// so a service that stands in for one names itself here.
    #[derive(Clone)]
    pub struct LocalLambdaUrl;
}

/// The self-hosted storage's own key pair, when both halves are set.
fn local_s3_key_pair() -> Option<(String, String)> {
    key_pair(
        LocalS3AccessKeyId::new().map(|key| key.as_ref().to_owned()),
        LocalS3SecretAccessKey::new().map(|key| key.as_ref().to_owned()),
    )
}

/// Both halves, or `None` when either is missing or blank.
fn key_pair(id: Option<String>, secret: Option<String>) -> Option<(String, String)> {
    let set = |value: Option<String>| value.filter(|value| !value.trim().is_empty());
    set(id).zip(set(secret))
}

/// Whether distribution (CloudFront-style) links must carry a signature.
///
/// Real AWS checks one. A throwaway local stack has nothing that could, but a
/// self-hosted stack with its own storage key checks them at its proxy.
pub fn distribution_urls_need_signature() -> bool {
    !is_local_aws() || local_s3_key_pair().is_some()
}

/// Creates an S3 client.
///
/// `LOCAL_S3_URL`, when set, wins over `LOCAL_AWS_URL`, with the key pair of
/// `LOCAL_S3_ACCESS_KEY_ID` and `LOCAL_S3_SECRET_ACCESS_KEY` when that is set.
/// The SQS client keeps reading only `LOCAL_AWS_URL`.
#[cfg(feature = "s3")]
pub async fn s3_client() -> aws_sdk_s3::Client {
    let config = match LocalS3Url::new() {
        Some(url) => local_aws_config(url.as_ref()).await,
        None => get_macro_aws_config().await,
    };
    let mut s3_config =
        aws_sdk_s3::config::Builder::from(&config).force_path_style(is_local_object_store());
    if LocalS3Url::new().is_some()
        && let Some((id, secret)) = local_s3_key_pair()
    {
        s3_config = s3_config.credentials_provider(aws_sdk_s3::config::Credentials::new(
            id, secret, None, None, "local-s3",
        ));
    }
    aws_sdk_s3::Client::from_conf(s3_config.build())
}

/// True when object storage is a local endpoint rather than real AWS.
#[cfg(feature = "s3")]
fn is_local_object_store() -> bool {
    LocalS3Url::new().is_some() || is_local_aws()
}

/// Creates an SQS client
#[cfg(feature = "sqs")]
pub async fn sqs_client() -> aws_sdk_sqs::Client {
    aws_sdk_sqs::Client::new(&get_macro_aws_config().await)
}

/// Creates a aws_config to use.
/// If you provide `LOCAL_AWS_URL` environment variable we create a local aws
/// config with test credentials.
/// Otherwise we load normally.
pub async fn get_macro_aws_config() -> aws_config::SdkConfig {
    if let Some(local_aws_url) = LocalAwsUrl::new() {
        local_aws_config(local_aws_url.as_ref()).await
    } else {
        aws_config::defaults(aws_config::BehaviorVersion::latest())
            .region("us-east-1")
            .load()
            .await
    }
}

/// The config for a Lambda client: `LOCAL_LAMBDA_URL`, when set, wins over
/// `LOCAL_AWS_URL`.
pub async fn lambda_config() -> aws_config::SdkConfig {
    match LocalLambdaUrl::new() {
        Some(url) => local_aws_config(url.as_ref()).await,
        None => get_macro_aws_config().await,
    }
}

/// Creates an AWS SDK config pointed at a LocalStack endpoint.
pub async fn local_aws_config(local_aws_url: &str) -> aws_config::SdkConfig {
    aws_config::defaults(aws_config::BehaviorVersion::latest())
        .region("us-east-1")
        .test_credentials()
        .endpoint_url(local_aws_url)
        .load()
        .await
}

/// Returns if the aws config is local or not
pub fn is_local_aws() -> bool {
    LocalAwsUrl::new().is_some()
}

/// internal method to transform the local aws url
fn transform_local_url(url: &str, public_url: Option<&str>) -> String {
    // NOTE: it is ok to use expect as this is only run locally
    let parsed = url::Url::parse(url).expect("valid url");
    let host = parsed.host_str().unwrap();
    let port = parsed.port().unwrap_or(4566);
    let path = parsed.path();
    let query = parsed.query().map(|q| format!("?{q}")).unwrap_or_default();

    let origin = public_url
        .map(|url| url.trim_end_matches('/').to_owned())
        .unwrap_or_else(|| format!("http://localhost:{port}"));

    // Path-style LocalStack URLs generated inside Docker use `localstack` as
    // the host, which the browser on the host machine cannot resolve. Keep the
    // existing path (`/{bucket}/{key}`) and use the browser-facing origin.
    if host == "localstack" || host == "localhost" || host == "minio" {
        return format!("{origin}{path}{query}");
    }

    // hostname should be in the form {asset}.localstack or {asset}.localhost;
    // any other endpoint (a test's own, by address) is reachable as it is.
    let Some(asset) = host
        .strip_suffix(".localstack")
        .or_else(|| host.strip_suffix(".localhost"))
        .or_else(|| host.strip_suffix(".minio"))
    else {
        return url.to_owned();
    };

    format!("{origin}/{asset}{path}{query}")
}

/// Transforms a localstack url into one that will work within the app
/// For example, presigned urls for localstack come out as `http://{BUCKET_NAME}.localstack:{PORT}`
/// but we need them to be formulated as `http://localhost:{PORT}/bucket-name`.
/// `LOCAL_AWS_PUBLIC_URL`, when set by the local stack, supplies the browser-facing
/// endpoint so named instances can use their HTTPS storage proxy.
pub fn transform_aws_url(url: &str) -> String {
    if is_local_aws() || LocalS3Url::new().is_some() {
        let public_url = LocalAwsPublicUrl::new();
        return transform_local_url(url, public_url.as_ref().map(|url| url.as_ref()));
    }
    url.to_string()
}

/// internal method to transform a browser-facing local url into one reachable
/// from inside the docker network
fn transform_internal_url(url: &str, local_aws_url: &str, public_url: Option<&str>) -> String {
    // NOTE: it is ok to use expect as this is only run locally
    let parsed = url::Url::parse(url).expect("valid url");
    let host = parsed.host_str().unwrap();
    let path = parsed.path();
    let query = parsed.query().map(|q| format!("?{q}")).unwrap_or_default();

    // The HTTPS app proxy exposes storage below a path prefix. Match only
    // that configured endpoint and remove its prefix before calling S3.
    if let Some(public) = public_url.and_then(|url| url::Url::parse(url).ok())
        && parsed.origin() == public.origin()
        && let Some(key) = path.strip_prefix(&format!("{}/", public.path().trim_end_matches('/')))
    {
        return format!("{}/{key}{query}", local_aws_url.trim_end_matches('/'));
    }

    // Browser-facing local URLs use `localhost`, which inside a container
    // resolves to the container itself. Use the SDK endpoint, including its
    // internal port, so service-to-service fetches reach LocalStack. Leave any other
    // host untouched.
    if host == "localhost" || host == "localstack" || host == "minio" {
        return format!("{}{path}{query}", local_aws_url.trim_end_matches('/'));
    }

    url.to_string()
}

/// Transforms a browser-facing local URL into one reachable from inside the
/// app's own containers when fetching an object server-side.
///
/// The inverse of [`transform_aws_url`]: remove the configured public endpoint's
/// origin and proxy prefix so container clients reach LocalStack directly.
/// Legacy localhost URLs are also supported. No-op outside local AWS, and for a
/// signed distribution link: only the public proxy can check its signature.
pub fn transform_aws_url_for_internal_fetch(url: &str) -> String {
    if distribution_urls_need_signature() && is_signed_distribution_url(url) {
        return url.to_owned();
    }
    let endpoint = LocalS3Url::new()
        .map(|url| url.as_ref().to_owned())
        .or_else(|| LocalAwsUrl::new().map(|url| url.as_ref().to_owned()));
    if let Some(endpoint) = endpoint {
        let public_url = LocalAwsPublicUrl::new();
        return transform_internal_url(url, &endpoint, public_url.as_ref().map(|url| url.as_ref()));
    }
    url.to_string()
}

/// Whether `url` carries a CloudFront signature.
fn is_signed_distribution_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|url| url.query_pairs().any(|(name, _)| name == "Key-Pair-Id"))
}

#[cfg(test)]
mod test;
