#![deny(missing_docs)]
//! Part of `entity_registry`: the inbound adapters: HTTP routes, AI tools, workers and listeners that drive the core.
//!
//! Axum adapter that resolves who a public create request creates as.

use std::marker::PhantomData;

use axum::{
    extract::{FromRef, FromRequestParts},
    http::{StatusCode, request::Parts},
};
use model_owner::CreationPrincipal;
use {
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::AnyPrincipal, rox_authorization_inbound::RoxAuthorizationExtractor,
    rox_authorization_inbound::RoxAuthorizationRejection,
    rox_authorization_inbound::RoxAuthorizationState,
};

use entity_registry_core::creation_principal::NonUserOwners;
use entity_registry_core::creation_principal::resolve_creation_principal;

/// The verified principal a public create request creates as.
///
/// A caller that cannot create is rejected with 403 before the request body
/// is read.
pub struct CreationPrincipalExtractor<Auth> {
    /// Who the request creates as.
    pub principal: CreationPrincipal,
    _auth: PhantomData<fn() -> Auth>,
}

impl<S, Auth> FromRequestParts<S> for CreationPrincipalExtractor<Auth>
where
    RoxAuthorizationState<Auth>: FromRef<S>,
    NonUserOwners: FromRef<S>,
    Auth: RoxAuthorizationService,
    S: Send + Sync + 'static,
{
    type Rejection = RoxAuthorizationRejection;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let caller =
            RoxAuthorizationExtractor::<Auth, AnyPrincipal>::from_request_parts(parts, state)
                .await?;
        let principal =
            resolve_creation_principal(&caller.authorization, NonUserOwners::from_ref(state))
                .map_err(|error| {
                    tracing::info!(%error, "caller cannot create entities");
                    RoxAuthorizationRejection {
                        status: StatusCode::FORBIDDEN,
                        message: "forbidden".into(),
                        account_manager_scope: None,
                    }
                })?;
        Ok(Self {
            principal,
            _auth: PhantomData,
        })
    }
}
