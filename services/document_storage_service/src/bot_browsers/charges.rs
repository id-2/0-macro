//! Charging browser time to the bots that used it.
//!
//! Time is recorded in `ai_usage` as the bot's background work, in the same
//! transaction that notes how much of the browser is charged, so no second is
//! charged twice or lost, whichever instance gets there first.

use ai_usage_core::{
    AiFeature, CompletionUsage, ModelPricing, Price, RoutineUsage, Usage, UsageAmount,
};
use ai_usage_outbound::PgUsageRepo;
use anyhow::Context;
use bot_id::BotId;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;

/// What browser time is recorded as, in place of a model.
pub(super) const BROWSER_TIME: &str = "cloudflare-browser-run";

/// One credit is one micro-dollar, so an amount says its cost by itself.
const DOLLARS_PER_CREDIT: f32 = 0.000_001;

const SECS_PER_HOUR: i64 = 3_600;

/// What `secs` cost, rounded up to a whole micro-dollar.
fn cost_micros(secs: i64, price_per_hour_micros: i64) -> i64 {
    let cost = i128::from(secs) * i128::from(price_per_hour_micros);
    let hour = i128::from(SECS_PER_HOUR);
    i64::try_from((cost + hour - 1) / hour).unwrap_or(i64::MAX)
}

/// Charge a browser of `bot` for having run `to_secs`, less what it was charged
/// before. Safe to repeat.
pub(super) async fn charge_until(
    db: &PgPool,
    bot: BotId,
    browser_session: &str,
    to_secs: u64,
) -> anyhow::Result<()> {
    let to_secs = i64::try_from(to_secs).context("a browser ran for ever")?;
    let mut tx = db.begin().await?;
    let browser = sqlx::query!(
        r#"
        SELECT id, user_id, agent_session_id, run_id, routine_id, routine_root_id,
               price_per_hour_micros, charged_secs, charged_micros
        FROM bot_browser_sessions
        WHERE bot_id = $1 AND browser_session_id = $2
        FOR UPDATE
        "#,
        bot.as_uuid(),
        browser_session,
    )
    .fetch_optional(&mut *tx)
    .await?
    .context("no such browser to charge")?;
    if to_secs <= browser.charged_secs {
        return Ok(());
    }

    let total_micros = cost_micros(to_secs, browser.price_per_hour_micros);
    let micros = u64::try_from(total_micros - browser.charged_micros).unwrap_or(0);
    if micros > 0 {
        let owner = RoxUserIdStr::try_from(browser.user_id)
            .map_err(|_| anyhow::anyhow!("a browser's owner is not a user"))?;
        let amount = UsageAmount::ProviderCredits { credits: micros };
        let pricing = ModelPricing::ProviderCredits {
            per_credit: DOLLARS_PER_CREDIT,
        };
        let usage = CompletionUsage {
            feature: AiFeature::BotBackground,
            user: owner,
            entity: None,
            agent_api_key_id: None,
            agent_session_id: Some(browser.agent_session_id),
            agent_user_id: None,
            bot_id: Some(bot.as_uuid()),
            routine: browser.routine_id.zip(browser.routine_root_id).map(
                |(routine_id, root_id)| RoutineUsage {
                    routine_id,
                    root_id,
                    run_id: browser.run_id,
                    step: None,
                },
            ),
            sponsorship_hold_id: None,
            cost: Usage {
                amount,
                model: BROWSER_TIME.to_owned(),
                price: Price::compute(pricing, amount),
                created_at: chrono::Utc::now(),
            },
        };
        // The daily limit pays for it, so it counts toward no allowance.
        PgUsageRepo::insert_usage_in(&mut *tx, &usage, false)
            .await
            .context("could not record browser time")?;
    }
    sqlx::query!(
        r#"
        UPDATE bot_browser_sessions SET charged_secs = $2, charged_micros = $3
        WHERE id = $1
        "#,
        browser.id,
        to_secs,
        total_micros,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}
