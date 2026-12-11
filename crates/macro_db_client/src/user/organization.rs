use std::collections::HashSet;

/// Builds the lookup candidates for `OrganizationEmailMatches`.
///
/// Exact email matches are preserved for existing verified bindings, while the
/// issued `@rox.one` mailbox domain is never eligible for domain-wide auto-join.
pub fn organization_match_candidates(email: &str) -> Vec<String> {
    let normalized = email.trim().to_ascii_lowercase();
    let mut options = vec![normalized.clone()];
    if let Some((_, domain)) = normalized.rsplit_once('@')
        && !domain.is_empty()
        && !domain.eq_ignore_ascii_case(macro_user_id::handle::ROX_MAIL_DOMAIN)
    {
        options.push(domain.to_owned());
    }
    options
}

/// Matches a user to an organization based on their email
#[tracing::instrument(skip(db))]
pub async fn match_user_to_organization(
    db: &sqlx::Pool<sqlx::Postgres>,
    email: &str,
) -> anyhow::Result<Option<i32>> {
    let email_options = organization_match_candidates(email);

    let organization_id = sqlx::query!(
        r#"
        SELECT "organizationId" as organization_id
        FROM "OrganizationEmailMatches"
        WHERE email = ANY($1)
        "#,
        &email_options
    )
    .map(|row| row.organization_id)
    .fetch_optional(db)
    .await?;

    Ok(organization_id)
}

/// Given a users email, returns the roles that user has in the organization
/// We require the email to check for potential `OrganizationIT` and `OrganizationBilling` roles
#[tracing::instrument(skip(db))]
pub async fn get_organization_roles_for_user(
    db: &sqlx::Pool<sqlx::Postgres>,
    organization_id: i32,
    email: &str,
) -> anyhow::Result<HashSet<String>> {
    let roles = sqlx::query!(
        r#"
        SELECT "roleId" as id
        FROM "RolesOnOrganizations"
        WHERE "organizationId" = $1
        "#,
        organization_id
    )
    .map(|row| row.id)
    .fetch_all(db)
    .await?;

    let mut roles: HashSet<String> = roles.into_iter().collect();

    // Check for organization it
    let it = sqlx::query!(
        r#"
        SELECT "organizationId" as id
        FROM "OrganizationIT"
        WHERE "email" = $1
        "#,
        email
    )
    .fetch_optional(db)
    .await?;

    if it.is_some() {
        tracing::debug!("user is an organization it contact");
        roles.insert("organization_it".to_string());
    }

    let billing = sqlx::query!(
        r#"
        SELECT "organizationId" as id
        FROM "OrganizationBilling"
        WHERE "email" = $1
        "#,
        email
    )
    .fetch_optional(db)
    .await?;

    if billing.is_some() {
        tracing::debug!("user is an organization billing contact");
        roles.insert("manage_organization_subscription".to_string());
    }

    Ok(roles)
}
