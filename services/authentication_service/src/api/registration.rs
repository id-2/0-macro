use axum::{Router, routing::post};
use tower_cookies::CookieManagerLayer;

use crate::api::context::ApiContext;

pub(in crate::api) mod complete;
pub(in crate::api) mod handles;

pub fn router() -> Router<ApiContext> {
    Router::new()
        .route("/handles", post(handles::handler))
        .route("/complete", post(complete::handler))
        .layer(CookieManagerLayer::new())
}
