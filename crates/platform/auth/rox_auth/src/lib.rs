pub mod constant;
pub mod credential;
pub mod error;
pub mod headers;
mod internal_api_key;
pub mod rox_api_token;
pub mod middleware;

pub use constant::SessionCookieScope;
pub use internal_api_key::InternalApiKey;

pub type Result<T, E = error::RoxAuthError> = std::result::Result<T, E>;
