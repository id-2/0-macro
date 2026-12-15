//! Account state and access generation checks for session tokens (RX owner admin U8).
//!
//! A token minted before the account closed carries an older generation (or no
//! claim at all); after the close — and after the restore, which advances the
//! generation again — the token must stop authorizing even though its
//! signature and expiry are still valid. A token minted after the restore
//! carries the new generation and works.

use std::time::{SystemTime, UNIX_EPOCH};

use jsonwebtoken::{Algorithm, EncodingKey, Header};

use super::*;

fn token_with_generation(generation: Option<i64>) -> RoxAccessToken {
    RoxAccessToken {
        aud: "test-audience".to_string(),
        exp: 0,
        tid: "tenant_id".to_string(),
        iss: "test.rox.one".to_string(),
        email: "test@rox.one".to_string(),
        fusion_user_id: "fusion_testing".to_string(),
        rox_user_id: "macro|testing".to_string(),
        rox_organization_id: None,
        root_rox_id: None,
        access_generation: generation,
    }
}

fn args() -> JwtValidationArgs {
    JwtValidationArgs {
        audience: Audience::new_testing("test-aud"),
        issuer: Issuer::new_testing("test-iss"),
        jwt_secret: LocalOrRemoteSecret::Local(JwtSecretKey::new_testing("test-jwt-secret")),
        rox_api_token_public_key: LocalOrRemoteSecret::Local(
            RoxApiTokenPublicKey::new_testing(""),
        ),
        rox_api_token_issuer: RoxApiTokenIssuer::new_testing(""),
    }
}

#[test]
fn accepts_current_generation() {
    let token = token_with_generation(Some(2));
    assert!(ensure_access_current(&token, "active", 2).is_ok());
}

#[test]
fn accepts_legacy_token_before_any_closure() {
    // No claim counts as generation 0, matching an account that never closed.
    let token = token_with_generation(None);
    assert!(ensure_access_current(&token, "active", 0).is_ok());
}

#[test]
fn rejects_closed_account_even_with_matching_generation() {
    let token = token_with_generation(Some(1));
    let err = ensure_access_current(&token, "closed", 1).unwrap_err();
    assert_eq!(
        err,
        AccessCheckError::AccountNotActive {
            status: "closed".to_string(),
        }
    );
}

#[test]
fn rejects_suspended_account() {
    let token = token_with_generation(Some(0));
    let err = ensure_access_current(&token, "suspended", 0).unwrap_err();
    assert_eq!(
        err,
        AccessCheckError::AccountNotActive {
            status: "suspended".to_string(),
        }
    );
}

#[test]
fn rejects_stale_generation_after_close_and_restore() {
    // Close advanced 0 -> 1, restore advanced 1 -> 2.
    let token = token_with_generation(Some(0));
    let err = ensure_access_current(&token, "active", 2).unwrap_err();
    assert_eq!(
        err,
        AccessCheckError::StaleGeneration {
            token_generation: 0,
            account_generation: 2,
        }
    );
}

#[test]
fn rejects_missing_claim_once_generation_advanced() {
    let token = token_with_generation(None);
    let err = ensure_access_current(&token, "active", 1).unwrap_err();
    assert_eq!(
        err,
        AccessCheckError::StaleGeneration {
            token_generation: 0,
            account_generation: 1,
        }
    );
}

#[test]
fn minted_token_carries_its_generation() -> anyhow::Result<()> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as usize;
    let claims = serde_json::json!({
        "aud": "test-aud",
        "exp": now + 3600,
        "tid": "tenant-1",
        "iss": "test-iss",
        "email": "gen@rox.one",
        "fusion_user_id": "fa-gen",
        "rox_user_id": "macro|gen@rox.one",
        "access_generation": 3,
    });
    let token = jsonwebtoken::encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(b"test-jwt-secret"),
    )?;

    let validated = validate_macro_access_token(&token, &args())?;
    assert_eq!(validated.access_generation, Some(3));
    assert!(ensure_access_current(&validated, "active", 3).is_ok());

    Ok(())
}

#[test]
fn expired_token_still_reveals_its_generation() -> anyhow::Result<()> {
    let past = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as usize
        - 10000;
    let claims = serde_json::json!({
        "aud": "test-aud",
        "exp": past,
        "tid": "tenant-1",
        "iss": "test-iss",
        "email": "gen@rox.one",
        "fusion_user_id": "fa-gen",
        "rox_user_id": "macro|gen@rox.one",
        "access_generation": 1,
    });
    let token = jsonwebtoken::encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(b"test-jwt-secret"),
    )?;

    let validated = decode_macro_access_token_claims_allow_expired(&token, &args())?;
    assert_eq!(validated.access_generation, Some(1));
    // Generation 1 against a restored account at generation 2: stale.
    assert!(ensure_access_current(&validated, "active", 2).is_err());

    Ok(())
}
