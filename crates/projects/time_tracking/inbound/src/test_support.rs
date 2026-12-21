//! Test doubles for the inbound adapters.

/// A bearer token is the user id it stands for.
#[derive(Clone)]
pub(crate) struct BearerIsUser;

impl rox_authorization_core::ports::RoxAuthorizationService for BearerIsUser {
    async fn authorize(
        &self,
        jwt: &str,
    ) -> Result<
        model_user::UserContext,
        rootcause::Report<rox_authorization_core::models::RoxAuthorizationError>,
    > {
        if !jwt.starts_with("macro|") {
            return Err(rootcause::Report::new(
                rox_authorization_core::models::RoxAuthorizationError::InvalidCredentials,
            ));
        }
        Ok(model_user::UserContext {
            user_id: jwt.to_string(),
            fusion_user_id: "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb".to_string(),
            permissions: None,
            organization_id: None,
        })
    }

    async fn authorize_identity(
        &self,
        jwt: &str,
    ) -> Result<
        rox_authorization_core::models::ValidatedCredential,
        rootcause::Report<rox_authorization_core::models::RoxAuthorizationError>,
    > {
        self.authorize(jwt)
            .await
            .map(rox_authorization_core::models::ValidatedCredential::session)
    }

    async fn authorize_internal(
        &self,
        _provided_key: &str,
        _claims: rox_authorization_core::models::InternalIdentityClaims,
    ) -> Result<
        Option<model_user::UserContext>,
        rootcause::Report<rox_authorization_core::models::RoxAuthorizationError>,
    > {
        Err(rootcause::Report::new(
            rox_authorization_core::models::RoxAuthorizationError::InvalidCredentials,
        ))
    }
}
