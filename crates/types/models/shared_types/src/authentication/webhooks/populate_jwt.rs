#[derive(serde::Serialize, serde::Deserialize, Debug)]
pub struct PopulateJwtWebhook {
    /// The email to get user information with
    pub email: String,
}

#[derive(serde::Serialize, serde::Deserialize, Debug)]
pub struct PopulateJwtWebhookResponse {
    /// The user id
    pub user_id: String,
    /// The organization id
    pub organization_id: Option<i32>,
    /// The root rox_user id (FusionAuth user id). This may not be the same as the FusionAuth user id
    /// that logs in. This is due to supporting multi-account linking.
    /// The UUID that is returned here is should be the source of truth for the user.
    pub root_rox_id: Option<uuid::Uuid>,
    /// The linked account's current access generation, if the profile is
    /// linked to an account. The JWT populate lambda copies this into the
    /// token's `access_generation` claim, so a token minted before a closure
    /// stops authorizing once the generation advances (and after a restore).
    /// Absent for profiles that were never linked; those tokens count as
    /// generation 0.
    pub access_generation: Option<i64>,
}
