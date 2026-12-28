//! What the owner sets for everyone: which spaces, plugins and themes are
//! offered, and the theme, model, skills and Home a person starts with.
//!
//! Offering something never installs it, and a person's own choice always wins
//! over a starting value. Nothing changes until the owner sets an area.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use home_layouts_core::models::{HomeLayout, HomeWidgetPlacement};
use home_layouts_outbound::pg_home_layouts_repo::{
    GlobalLayoutError, global_layout, replace_global_layout,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use skills_registry_core::models::{
    MAX_SKILL_DESCRIPTION_CHARS, MAX_SKILL_MARKDOWN_BYTES, MAX_SKILL_TAGS, MAX_SKILL_TITLE_CHARS,
    compute_markdown_sha256, extract_frontmatter_json, normalize_skill_slug,
};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use super::{
    owner_change::{Change, ChangeError},
    owner_probe,
};

#[cfg(test)]
mod test;

/// Most entries one list may hold.
const MAX_ITEMS: usize = 200;
/// Longest plugin, theme, space or model id.
const MAX_ID_CHARS: usize = 128;
/// Hiding Home would leave the app without a page to open.
const ALWAYS_SHOWN_SPACE: &str = "home";
/// Author of the skills the owner added, which tells them from built-in ones.
const OWNER_AUTHOR: &str = "owner";
/// Starts the name of every skill the owner adds. A release seeds its built-in
/// skills by name, and a taken one would stop all of them.
const SHARED_SKILL_PREFIX: &str = "shared-";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Area {
    Spaces,
    Plugins,
    Themes,
    Models,
    Skills,
    Home,
}

impl Area {
    fn name(self) -> &'static str {
        match self {
            Self::Spaces => "spaces",
            Self::Plugins => "plugins",
            Self::Themes => "themes",
            Self::Models => "models",
            Self::Skills => "skills",
            Self::Home => "home",
        }
    }
}

/// Every command replaces its whole area and names the revision it was made on.
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum DefaultsCommand {
    SaveSpaces {
        expected_revision: i32,
        hidden: BTreeSet<String>,
    },
    SavePlugins {
        expected_revision: i32,
        unavailable: BTreeSet<String>,
    },
    SaveThemes {
        expected_revision: i32,
        #[serde(default)]
        light: Option<String>,
        #[serde(default)]
        dark: Option<String>,
        unavailable: BTreeSet<String>,
    },
    SaveModels {
        expected_revision: i32,
        #[serde(default)]
        chat: Option<String>,
    },
    SaveSkills {
        expected_revision: i32,
        off: BTreeSet<Uuid>,
        unavailable: BTreeSet<Uuid>,
    },
    /// Give everyone a skill, or a new version of one given before.
    PublishSkill {
        expected_revision: i32,
        slug: String,
        title: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        tags: Vec<String>,
        markdown_body: String,
    },
    /// The Home a person sees without one of their own or their team's.
    /// Absent widgets return to the built-in one.
    SaveHome {
        expected_revision: i32,
        #[serde(default)]
        widgets: Option<Vec<HomeWidgetPlacement>>,
    },
}

enum Action {
    /// Store the area's new value.
    Value(Value),
    Home(Option<HomeLayout>),
    Publish(Box<SkillDraft>),
}

struct SkillDraft {
    /// The skill given before under this name, if any.
    existing: Option<Uuid>,
    slug: String,
    title: String,
    description: String,
    tags: Vec<String>,
    markdown_body: String,
    sha256: String,
}

pub(crate) struct Prepared {
    area: Area,
    /// The revision after the change.
    revision: i32,
    action: Action,
}

pub(crate) async fn prepare(
    conn: &mut PgConnection,
    input: &Value,
) -> Result<(Change, Prepared), ChangeError> {
    let command = DefaultsCommand::deserialize(input).map_err(|_| ChangeError::Invalid)?;
    match command {
        DefaultsCommand::SaveSpaces {
            expected_revision,
            hidden,
        } => {
            if !valid_ids(&hidden) || hidden.contains(ALWAYS_SHOWN_SPACE) {
                return Err(ChangeError::Invalid);
            }
            let after = json!({ "hidden": hidden });
            replace(conn, Area::Spaces, expected_revision, after).await
        }
        DefaultsCommand::SavePlugins {
            expected_revision,
            unavailable,
        } => {
            if !valid_ids(&unavailable) {
                return Err(ChangeError::Invalid);
            }
            let after = json!({ "unavailable": unavailable });
            replace(conn, Area::Plugins, expected_revision, after).await
        }
        DefaultsCommand::SaveThemes {
            expected_revision,
            light,
            dark,
            unavailable,
        } => {
            let starting = [&light, &dark];
            let valid = valid_ids(&unavailable)
                && starting
                    .into_iter()
                    .flatten()
                    .all(|id| valid_id(id) && !unavailable.contains(id));
            if !valid {
                return Err(ChangeError::Invalid);
            }
            let after = json!({ "light": light, "dark": dark, "unavailable": unavailable });
            replace(conn, Area::Themes, expected_revision, after).await
        }
        DefaultsCommand::SaveModels {
            expected_revision,
            chat,
        } => {
            if !chat.as_deref().is_none_or(valid_id) {
                return Err(ChangeError::Invalid);
            }
            let after = json!({ "chat": chat });
            replace(conn, Area::Models, expected_revision, after).await
        }
        DefaultsCommand::SaveSkills {
            expected_revision,
            off,
            unavailable,
        } => {
            if off.len() + unavailable.len() > MAX_ITEMS || !off.is_disjoint(&unavailable) {
                return Err(ChangeError::Invalid);
            }
            shared_skills_exist(conn, off.union(&unavailable).copied().collect()).await?;
            let after = json!({ "off": off, "unavailable": unavailable });
            replace(conn, Area::Skills, expected_revision, after).await
        }
        DefaultsCommand::PublishSkill {
            expected_revision,
            slug,
            title,
            description,
            tags,
            markdown_body,
        } => {
            let draft = skill_draft(slug, title, description, tags, markdown_body)?;
            publish(conn, expected_revision, draft).await
        }
        DefaultsCommand::SaveHome {
            expected_revision,
            widgets,
        } => {
            let layout = widgets.map(|widgets| HomeLayout { widgets });
            if let Some(layout) = &layout {
                layout.validate().map_err(|_| ChangeError::Invalid)?;
            }
            lock(conn, Area::Home, expected_revision).await?;
            let before = global_layout(&mut *conn).await?;
            if before == layout {
                return Err(ChangeError::Invalid);
            }
            Ok(prepared(
                Area::Home,
                expected_revision,
                json!({ "widgets": before.map(|layout| layout.widgets) }),
                json!({ "widgets": layout.as_ref().map(|layout| &layout.widgets) }),
                Action::Home(layout),
            ))
        }
    }
}

/// Locks an area's row and returns its value.
async fn lock(
    conn: &mut PgConnection,
    area: Area,
    expected_revision: i32,
) -> Result<Value, ChangeError> {
    let row =
        sqlx::query("SELECT revision, value FROM owner_global_defaults WHERE area = $1 FOR UPDATE")
            .bind(area.name())
            .fetch_optional(conn)
            .await?
            .ok_or(ChangeError::Missing)?;
    if row.try_get::<i32, _>("revision")? != expected_revision {
        return Err(ChangeError::Conflict);
    }
    Ok(row.try_get("value")?)
}

async fn replace(
    conn: &mut PgConnection,
    area: Area,
    revision: i32,
    after: Value,
) -> Result<(Change, Prepared), ChangeError> {
    let before = lock(conn, area, revision).await?;
    if set_fields(&before) == set_fields(&after) {
        return Err(ChangeError::Invalid);
    }
    let action = Action::Value(after.clone());
    Ok(prepared(area, revision, before, after, action))
}

/// The fields that say something: a missing one, a null and an empty list are
/// all "nothing set".
fn set_fields(value: &Value) -> Vec<(&String, &Value)> {
    value
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, field)| !field.is_null() && field.as_array().is_none_or(|l| !l.is_empty()))
        .collect()
}

fn prepared(
    area: Area,
    revision: i32,
    before: Value,
    after: Value,
    action: Action,
) -> (Change, Prepared) {
    let described = |mut value: Value, revision: i32| {
        value["area"] = json!(area.name());
        value["revision"] = json!(revision);
        value
    };
    (
        Change {
            target: Uuid::new_v5(
                &Uuid::NAMESPACE_OID,
                format!("rox-global-defaults:{}", area.name()).as_bytes(),
            ),
            before: described(before, revision),
            after: described(after, revision + 1),
        },
        Prepared {
            area,
            revision: revision + 1,
            action,
        },
    )
}

fn valid_id(id: &str) -> bool {
    let chars = id.chars().count();
    (1..=MAX_ID_CHARS).contains(&chars) && id.trim() == id && !id.chars().any(char::is_control)
}

fn valid_ids(ids: &BTreeSet<String>) -> bool {
    ids.len() <= MAX_ITEMS && ids.iter().all(|id| valid_id(id))
}

/// Only skills everyone is offered can be switched for everyone.
async fn shared_skills_exist(conn: &mut PgConnection, ids: Vec<Uuid>) -> Result<(), ChangeError> {
    let found: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM skills
         WHERE id = ANY($1) AND scope_kind IN ('system', 'extension')",
    )
    .bind(&ids)
    .fetch_one(conn)
    .await?;
    if usize::try_from(found) == Ok(ids.len()) {
        Ok(())
    } else {
        Err(ChangeError::Missing)
    }
}

fn skill_draft(
    slug: String,
    title: String,
    description: String,
    tags: Vec<String>,
    markdown_body: String,
) -> Result<SkillDraft, ChangeError> {
    let title = title.trim();
    let description = description.trim();
    let tags: BTreeSet<String> = tags.iter().map(|tag| tag.trim().to_lowercase()).collect();
    let valid = (1..=MAX_SKILL_TITLE_CHARS).contains(&title.chars().count())
        && description.chars().count() <= MAX_SKILL_DESCRIPTION_CHARS
        && !markdown_body.trim().is_empty()
        && markdown_body.len() <= MAX_SKILL_MARKDOWN_BYTES
        && tags.len() <= MAX_SKILL_TAGS
        && tags.iter().all(|tag| valid_id(tag));
    if !valid {
        return Err(ChangeError::Invalid);
    }
    let name = normalize_skill_slug(&slug).map_err(|_| ChangeError::Invalid)?;
    let name = name.strip_prefix(SHARED_SKILL_PREFIX).unwrap_or(&name);
    Ok(SkillDraft {
        existing: None,
        slug: normalize_skill_slug(&format!("{SHARED_SKILL_PREFIX}{name}"))
            .map_err(|_| ChangeError::Invalid)?,
        title: title.to_owned(),
        description: description.to_owned(),
        tags: tags.into_iter().collect(),
        sha256: compute_markdown_sha256(&markdown_body),
        markdown_body,
    })
}

async fn publish(
    conn: &mut PgConnection,
    expected_revision: i32,
    mut draft: SkillDraft,
) -> Result<(Change, Prepared), ChangeError> {
    lock(conn, Area::Skills, expected_revision).await?;
    let current = sqlx::query(
        "SELECT s.id, s.title, s.description, s.tags, r.content_sha256, r.created_by
         FROM skills s JOIN skill_revisions r ON r.id = s.latest_revision_id
         WHERE s.scope_kind = 'system' AND s.slug = $1 AND s.archived_at IS NULL
         FOR UPDATE OF s",
    )
    .bind(&draft.slug)
    .fetch_optional(conn)
    .await?;
    // The text itself stays out of the journal: the digest identifies it.
    let described = |title: &str, description: &str, tags: &[String], sha256: &str| {
        json!({ "slug": draft.slug, "title": title, "description": description,
                "tags": tags, "sha256": sha256 })
    };
    let after = described(&draft.title, &draft.description, &draft.tags, &draft.sha256);
    let before = match &current {
        None => json!({}),
        Some(row) => {
            // Not one the owner added: a release would put its own text back.
            if row.try_get::<String, _>("created_by")? != OWNER_AUTHOR {
                return Err(ChangeError::Conflict);
            }
            draft.existing = Some(row.try_get("id")?);
            described(
                row.try_get("title")?,
                row.try_get("description")?,
                &row.try_get::<Vec<String>, _>("tags")?,
                row.try_get("content_sha256")?,
            )
        }
    };
    if before == after {
        return Err(ChangeError::Invalid);
    }
    Ok(prepared(
        Area::Skills,
        expected_revision,
        json!({ "published": before }),
        json!({ "published": after }),
        Action::Publish(Box::new(draft)),
    ))
}

impl Prepared {
    pub(crate) async fn apply(
        self,
        conn: &mut PgConnection,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        let mut result = json!({ "area": self.area.name(), "revision": self.revision });
        let value = match self.action {
            Action::Value(value) => Some(value),
            Action::Home(layout) => {
                replace_global_layout(&mut *conn, layout)
                    .await
                    .map_err(|error| match error {
                        GlobalLayoutError::Layout(_) => ChangeError::Invalid,
                        GlobalLayoutError::Database(error) => error.into(),
                    })?;
                None
            }
            Action::Publish(draft) => {
                result["skill_id"] = json!(write_skill(conn, *draft).await?);
                None
            }
        };
        let updated = sqlx::query(
            "UPDATE owner_global_defaults
             SET revision = $2, value = COALESCE($3, value), updated_by_command_id = $4,
                 updated_at = now()
             WHERE area = $1 AND revision = $2 - 1",
        )
        .bind(self.area.name())
        .bind(self.revision)
        .bind(value)
        .bind(command_id)
        .execute(conn)
        .await?;
        if updated.rows_affected() != 1 {
            return Err(ChangeError::Conflict);
        }
        Ok(result)
    }
}

/// Adds the skill with its first revision, or the next revision of a known one.
async fn write_skill(conn: &mut PgConnection, draft: SkillDraft) -> Result<Uuid, ChangeError> {
    let skill_id = draft.existing.unwrap_or_else(Uuid::now_v7);
    let revision_id = Uuid::now_v7();
    if draft.existing.is_none() {
        sqlx::query(
            "INSERT INTO skills (id, slug, scope_kind, title) VALUES ($1, $2, 'system', $3)",
        )
        .bind(skill_id)
        .bind(&draft.slug)
        .bind(&draft.title)
        .execute(&mut *conn)
        .await?;
    }
    sqlx::query(
        "INSERT INTO skill_revisions
           (id, skill_id, revision_number, content_sha256, markdown_body, frontmatter_json,
            created_by)
         SELECT $1, $2, COALESCE(max(revision_number), 0) + 1, $3, $4, $5, $6
         FROM skill_revisions WHERE skill_id = $2",
    )
    .bind(revision_id)
    .bind(skill_id)
    .bind(&draft.sha256)
    .bind(&draft.markdown_body)
    .bind(extract_frontmatter_json(&draft.markdown_body))
    .bind(OWNER_AUTHOR)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "UPDATE skills SET latest_revision_id = $2, title = $3, description = $4, tags = $5,
                           updated_at = now()
         WHERE id = $1",
    )
    .bind(skill_id)
    .bind(revision_id)
    .bind(&draft.title)
    .bind(&draft.description)
    .bind(&draft.tags)
    .execute(conn)
    .await?;
    Ok(skill_id)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DefaultsQuery {}

pub(crate) fn check(query: &Value) -> Result<(), ChangeError> {
    DefaultsQuery::deserialize(query)
        .map(|_| ())
        .map_err(|_| ChangeError::Invalid)
}

/// Every area as set now, with what each one reaches.
pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    check(&query)?;
    let rows = sqlx::query("SELECT area, revision, value, updated_at FROM owner_global_defaults")
        .fetch_all(&mut *conn)
        .await?;
    let mut areas = json!({});
    for row in &rows {
        let revision: i32 = row.try_get("revision")?;
        let updated_at: DateTime<Utc> = row.try_get("updated_at")?;
        areas[row.try_get::<&str, _>("area")?] = json!({
            "revision": revision,
            // The first revision is the untouched one.
            "changed_at": (revision > 1).then_some(updated_at),
            "value": row.try_get::<Value, _>("value")?,
        });
    }
    let home = global_layout(&mut *conn).await?;
    areas["home"]["value"] = json!({ "widgets": home.map(|layout| layout.widgets) });
    Ok(json!({
        "areas": areas,
        "skills": shared_skills(conn).await?,
        "plugins": installed_plugins(conn).await?,
        "generated_at": Utc::now(),
    }))
}

/// The skills everyone is offered, and how many people or teams chose for
/// themselves. `null` when the count took too long.
async fn shared_skills(conn: &mut PgConnection) -> Result<Option<Vec<Value>>, ChangeError> {
    let rows = owner_probe::fetch(
        conn,
        sqlx::query(
            "SELECT s.id, s.slug, s.title, s.description, s.scope_kind, r.created_by,
                    COALESCE(i.chose_on, 0) AS chose_on,
                    COALESCE(i.chose_off, 0) AS chose_off
             FROM skills s
             JOIN skill_revisions r ON r.id = s.latest_revision_id
             LEFT JOIN (
                 SELECT skill_id, count(*) FILTER (WHERE enabled) AS chose_on,
                        count(*) FILTER (WHERE NOT enabled) AS chose_off
                 FROM skill_installations GROUP BY skill_id
             ) i ON i.skill_id = s.id
             WHERE s.scope_kind IN ('system', 'extension') AND s.archived_at IS NULL
             ORDER BY s.title, s.id
             LIMIT 500",
        ),
    )
    .await?;
    rows.map(|rows| {
        rows.iter()
            .map(|row| {
                let source = match row.try_get::<&str, _>("scope_kind")? {
                    "extension" => "plugin",
                    _ if row.try_get::<&str, _>("created_by")? == OWNER_AUTHOR => "owner",
                    _ => "built_in",
                };
                Ok(json!({
                    "id": row.try_get::<Uuid, _>("id")?,
                    "slug": row.try_get::<&str, _>("slug")?,
                    "title": row.try_get::<&str, _>("title")?,
                    "description": row.try_get::<&str, _>("description")?,
                    "source": source,
                    "chose_on": row.try_get::<i64, _>("chose_on")?,
                    "chose_off": row.try_get::<i64, _>("chose_off")?,
                }))
            })
            .collect()
    })
    .transpose()
}

/// Installed plugins by package. `null` when the count took too long.
async fn installed_plugins(conn: &mut PgConnection) -> Result<Option<Vec<Value>>, ChangeError> {
    let rows = owner_probe::fetch(
        conn,
        sqlx::query(
            "SELECT package_id, count(*) AS installed,
                    count(*) FILTER (WHERE enabled) AS enabled
             FROM extension_installs WHERE removed_at IS NULL
             GROUP BY package_id ORDER BY installed DESC, package_id LIMIT 500",
        ),
    )
    .await?;
    rows.map(|rows| {
        rows.iter()
            .map(|row| {
                Ok(json!({
                    "package_id": row.try_get::<&str, _>("package_id")?,
                    "installed": row.try_get::<i64, _>("installed")?,
                    "enabled": row.try_get::<i64, _>("enabled")?,
                }))
            })
            .collect()
    })
    .transpose()
}

/// The part of the owner's settings the app itself applies. Plugins and skills
/// are applied by the servers that own them, Home by its own layouts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GlobalDefaults {
    /// Navigation ids left out of the menu.
    pub hidden_spaces: Vec<String>,
    /// Theme of light mode for people who have not picked one.
    pub light_theme: Option<String>,
    /// Theme of dark mode for people who have not picked one.
    pub dark_theme: Option<String>,
    /// Themes the picker leaves out.
    pub unavailable_themes: Vec<String>,
    /// Model, or release channel, new chats with Rox start on for people
    /// without a default of their own.
    pub chat_model: Option<String>,
}

pub(crate) async fn for_app(db: &sqlx::PgPool) -> Result<GlobalDefaults, sqlx::Error> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Stored {
        hidden: Vec<String>,
        light: Option<String>,
        dark: Option<String>,
        unavailable: Vec<String>,
        chat: Option<String>,
    }

    let rows: Vec<(String, sqlx::types::Json<Stored>)> = sqlx::query_as(
        "SELECT area, value FROM owner_global_defaults
         WHERE area IN ('spaces', 'themes', 'models')",
    )
    .fetch_all(db)
    .await?;
    let mut defaults = GlobalDefaults::default();
    for (area, sqlx::types::Json(stored)) in rows {
        match area.as_str() {
            "spaces" => defaults.hidden_spaces = stored.hidden,
            "themes" => {
                defaults.light_theme = stored.light;
                defaults.dark_theme = stored.dark;
                defaults.unavailable_themes = stored.unavailable;
            }
            _ => defaults.chat_model = stored.chat,
        }
    }
    Ok(defaults)
}
