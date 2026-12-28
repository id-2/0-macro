//! The owner's plan constructor: description, benefits, sale, wanted prices and the
//! quotas a plan gives.
//!
//! The payment provider's price and the included AI allowance are startup
//! configuration, so they are shown and never changed here. A wanted price
//! that is not charged yet takes the plan off sale
//! ([`ai_billing_core::PlanTerms::on_sale`]).

use ai_billing_core::{AiPricing, PlanTerms, PlanTier};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection, Row};
use user_quota::storage_quota::PERSONAL_QUOTA_BYTES;
use uuid::Uuid;

use super::{
    owner_change::{Change, ChangeError},
    owner_probe,
};

#[cfg(test)]
mod test;

const MAX_BENEFITS: usize = 12;
/// $10,000 per seat per month: beyond it is a typing mistake.
const MAX_PRICE_CENTS: i64 = 1_000_000;
const MAX_ROUTINES: i32 = 100_000;
/// 100 TB per person.
const MAX_STORAGE_BYTES: i64 = 100 * PERSONAL_QUOTA_BYTES;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum PlanCommand {
    /// Replace everything the owner may change about one plan. An absent
    /// value returns to the built-in one.
    SaveTerms {
        tier: PlanTier,
        expected_revision: i32,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        benefits: Vec<String>,
        sale_closed: bool,
        #[serde(default)]
        monthly_price_cents: Option<i64>,
        #[serde(default)]
        annual_price_per_month_cents: Option<i64>,
        #[serde(default)]
        max_active_routines: Option<i32>,
        #[serde(default)]
        storage_quota_bytes: Option<i64>,
    },
}

#[derive(Clone, Debug, PartialEq, FromRow)]
struct Terms {
    description: Option<String>,
    benefits: Option<Vec<String>>,
    sale_closed: bool,
    monthly_price_cents: Option<i64>,
    annual_price_per_month_cents: Option<i64>,
    max_active_routines: Option<i32>,
    storage_quota_bytes: Option<i64>,
}

impl Terms {
    fn valid_for(&self, tier: PlanTier) -> bool {
        let price = |price: Option<i64>| price.is_none_or(|p| (1..=MAX_PRICE_CENTS).contains(&p));
        let free_is_unsold = tier.is_paid()
            || (!self.sale_closed
                && self.monthly_price_cents.is_none()
                && self.annual_price_per_month_cents.is_none());
        free_is_unsold
            && price(self.monthly_price_cents)
            && price(self.annual_price_per_month_cents)
            && self
                .max_active_routines
                .is_none_or(|limit| (1..=MAX_ROUTINES).contains(&limit))
            // Everyone already has the built-in amount and it is never taken
            // back, so a smaller one would promise something untrue.
            && self
                .storage_quota_bytes
                .is_none_or(|bytes| (PERSONAL_QUOTA_BYTES..=MAX_STORAGE_BYTES).contains(&bytes))
    }

    fn to_json(&self, revision: i32) -> Value {
        json!({
            "revision": revision,
            "description": self.description,
            "benefits": self.benefits,
            "sale_closed": self.sale_closed,
            "monthly_price_cents": self.monthly_price_cents,
            "annual_price_per_month_cents": self.annual_price_per_month_cents,
            "max_active_routines": self.max_active_routines,
            "storage_quota_bytes": self.storage_quota_bytes,
        })
    }

    /// The same sale rule checkout and plan changes apply.
    fn sale(&self, tier: PlanTier) -> &'static str {
        let terms = PlanTerms {
            sale_closed: self.sale_closed,
            monthly_price_cents: self.monthly_price_cents,
            annual_price_per_month_cents: self.annual_price_per_month_cents,
            ..PlanTerms::default()
        };
        if !tier.is_paid() {
            "free"
        } else if terms.sale_closed {
            "closed"
        } else if terms.price_differs(tier) {
            "price_not_charged_yet"
        } else {
            "open"
        }
    }
}

pub(crate) struct Prepared {
    tier: PlanTier,
    revision: i32,
    terms: Terms,
}

pub(crate) async fn prepare(
    conn: &mut PgConnection,
    input: &Value,
) -> Result<(Change, Prepared), ChangeError> {
    let PlanCommand::SaveTerms {
        tier,
        expected_revision,
        description,
        benefits,
        sale_closed,
        monthly_price_cents,
        annual_price_per_month_cents,
        max_active_routines,
        storage_quota_bytes,
    } = PlanCommand::deserialize(input).map_err(|_| ChangeError::Invalid)?;
    if benefits.len() > MAX_BENEFITS {
        return Err(ChangeError::Invalid);
    }
    let benefits = benefits
        .into_iter()
        .map(|line| text(Some(line), 120))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    let terms = Terms {
        description: text(description, 300)?,
        benefits: (!benefits.is_empty()).then_some(benefits),
        sale_closed,
        monthly_price_cents,
        annual_price_per_month_cents,
        max_active_routines,
        storage_quota_bytes,
    };
    if !terms.valid_for(tier) {
        return Err(ChangeError::Invalid);
    }
    let row = sqlx::query(
        "SELECT revision, description, benefits, sale_closed, monthly_price_cents,
                annual_price_per_month_cents, max_active_routines, storage_quota_bytes
         FROM owner_plan_terms WHERE tier = $1 FOR UPDATE",
    )
    .bind(tier.to_string())
    .fetch_optional(conn)
    .await?
    .ok_or(ChangeError::Missing)?;
    let revision: i32 = row.try_get("revision")?;
    if revision != expected_revision {
        return Err(ChangeError::Conflict);
    }
    let before = Terms::from_row(&row)?;
    if before == terms {
        return Err(ChangeError::Invalid);
    }
    let described = |terms: &Terms, revision| {
        let mut described = terms.to_json(revision);
        described["tier"] = json!(tier);
        described["sale"] = json!(terms.sale(tier));
        described
    };
    Ok((
        Change {
            target: target(tier),
            before: described(&before, revision),
            after: described(&terms, revision + 1),
        },
        Prepared {
            tier,
            revision: revision + 1,
            terms,
        },
    ))
}

impl Prepared {
    pub(crate) async fn apply(
        self,
        conn: &mut PgConnection,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        let updated = sqlx::query(
            "UPDATE owner_plan_terms
             SET revision = $2, description = $3, benefits = $4, sale_closed = $5,
                 monthly_price_cents = $6, annual_price_per_month_cents = $7,
                 max_active_routines = $8, storage_quota_bytes = $9,
                 updated_by_command_id = $10, updated_at = now()
             WHERE tier = $1 AND revision = $2 - 1",
        )
        .bind(self.tier.to_string())
        .bind(self.revision)
        .bind(&self.terms.description)
        .bind(&self.terms.benefits)
        .bind(self.terms.sale_closed)
        .bind(self.terms.monthly_price_cents)
        .bind(self.terms.annual_price_per_month_cents)
        .bind(self.terms.max_active_routines)
        .bind(self.terms.storage_quota_bytes)
        .bind(command_id)
        .execute(conn)
        .await?;
        if updated.rows_affected() != 1 {
            return Err(ChangeError::Conflict);
        }
        Ok(json!({"tier": self.tier, "revision": self.revision}))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlansQuery {}

pub(crate) fn check(query: &Value) -> Result<(), ChangeError> {
    PlansQuery::deserialize(query)
        .map(|_| ())
        .map_err(|_| ChangeError::Invalid)
}

/// Every plan: what is built in, what the owner changed, and who is on it.
pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    check(&query)?;
    let rows = sqlx::query(
        "SELECT tier, revision, updated_at, description, benefits, sale_closed,
                monthly_price_cents, annual_price_per_month_cents, max_active_routines,
                storage_quota_bytes
         FROM owner_plan_terms
         ORDER BY array_position(ARRAY['free','premium','business','max'], tier)",
    )
    .fetch_all(&mut *conn)
    .await?;
    let people = people(conn).await?;
    let plans = rows
        .iter()
        .map(|row| {
            let tier: PlanTier = row
                .try_get::<String, _>("tier")?
                .parse()
                .map_err(|_| ChangeError::Invalid)?;
            let revision: i32 = row.try_get("revision")?;
            let terms = Terms::from_row(row)?;
            let updated_at: DateTime<Utc> = row.try_get("updated_at")?;
            Ok(json!({
                "tier": tier,
                "sale": terms.sale(tier),
                "built_in": {
                    "monthly_price_cents": tier.monthly_price_cents(),
                    "annual_price_per_month_cents": tier.annual_price_per_month_cents(),
                    "max_active_routines": tier.default_max_active_routines(),
                    "storage_quota_bytes": PERSONAL_QUOTA_BYTES,
                },
                "terms": terms.to_json(revision),
                // The first revision is the untouched one.
                "changed_at": (revision > 1).then_some(updated_at),
                "people": people.as_ref().map(|people| people.on(tier)),
            }))
        })
        .collect::<Result<Vec<_>, ChangeError>>()?;
    Ok(json!({
        "plans": plans,
        "people_unknown": people.is_none().then_some(owner_probe::TOO_SLOW),
        "storage_max_bytes": MAX_STORAGE_BYTES,
        "generated_at": Utc::now(),
    }))
}

/// Adds the included AI allowance, which lives in startup configuration.
pub(crate) fn with_included_ai(mut page: Value, pricing: AiPricing) -> Value {
    for plan in page["plans"].as_array_mut().into_iter().flatten() {
        if let Ok(tier) = PlanTier::deserialize(&plan["tier"]) {
            plan["built_in"]["included_ai_cents"] = json!(tier.included_ai_cents_per_seat(pricing));
        }
    }
    page
}

/// Active people per plan, and how many of them the owner assigned it to.
struct People(Vec<(String, i64, i64)>);

impl People {
    fn on(&self, tier: PlanTier) -> Value {
        let tier = tier.to_string();
        let (total, assigned) = self
            .0
            .iter()
            .filter(|(plan, ..)| plan_name(plan) == tier)
            .fold((0, 0), |sum, (_, total, assigned)| {
                (sum.0 + total, sum.1 + assigned)
            });
        json!({"total": total, "assigned": assigned})
    }
}

/// `rox_pilot` is what an account without a subscription is stored as.
fn plan_name(stored: &str) -> &str {
    if stored == "rox_pilot" {
        "free"
    } else {
        stored
    }
}

async fn people(conn: &mut PgConnection) -> Result<Option<People>, ChangeError> {
    let rows = owner_probe::fetch(
        conn,
        sqlx::query(
            "SELECT e.plan_tier, count(*) AS total,
                    count(*) FILTER (WHERE e.source = 'manual') AS assigned
             FROM accounts a CROSS JOIN LATERAL owner_effective_entitlement(a.id, now()) e
             WHERE a.status = 'active' GROUP BY e.plan_tier",
        ),
    )
    .await?;
    rows.map(|rows| {
        rows.iter()
            .map(|row| {
                Ok((
                    row.try_get("plan_tier")?,
                    row.try_get("total")?,
                    row.try_get("assigned")?,
                ))
            })
            .collect::<Result<Vec<_>, ChangeError>>()
            .map(People)
    })
    .transpose()
}

/// Trimmed text up to `max` characters; an empty field is no text.
fn text(raw: Option<String>, max: usize) -> Result<Option<String>, ChangeError> {
    let text = raw.as_deref().map(str::trim).unwrap_or_default();
    match text.chars().count() {
        0 => Ok(None),
        length if length <= max => Ok(Some(text.to_owned())),
        _ => Err(ChangeError::Invalid),
    }
}

/// A stable audit target: a plan has no id of its own.
fn target(tier: PlanTier) -> Uuid {
    Uuid::new_v5(&Uuid::NAMESPACE_OID, format!("rox-plan:{tier}").as_bytes())
}
