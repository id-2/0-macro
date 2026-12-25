use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const PACKAGE_ID: &str = "rox.specialists";
pub const VERSION: &str = "0.1.1";

pub const MAX_INSTRUCTIONS_CHARS: usize = 4096;
pub const MAX_MEMORY_CHARS: usize = 3000;
pub const MAX_SETTINGS_JSON_CHARS: usize = 16384;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectRole {
    Owner,
    Member,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Specialist {
    pub id: String,
    pub profile_id: String,
    pub name: String,
    pub role: String,
    pub instructions: String,
    pub memory: String,
    pub memory_hash: String,
    pub settings_json: String,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectLink {
    pub specialist_id: String,
    pub project_id: String,
    pub role: ProjectRole,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionBinding {
    pub specialist_id: String,
    pub session_id: String,
    pub project_id: Option<String>,
    pub completed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub specialists: Vec<Specialist>,
    pub project_links: Vec<ProjectLink>,
    pub session_bindings: Vec<SessionBinding>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecialistErr {
    pub code: &'static str,
    pub detail: String,
}

impl SpecialistErr {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

pub fn state_hash(memory: &str, settings_json: &str) -> String {
    let mut h1: u32 = 0x811c_9dc5;
    let mut h2: u32 = 0x0100_0193;
    for (idx, b) in memory
        .as_bytes()
        .iter()
        .chain(std::iter::once(&0u8))
        .chain(settings_json.as_bytes().iter())
        .enumerate()
    {
        h1 = (h1 ^ u32::from(*b)).wrapping_mul(0x0100_0193);
        h2 = (h2 ^ (u32::from(*b).wrapping_add(idx as u32))).wrapping_mul(0x85eb_ca6b);
    }
    format!("{h1:08x}{h2:08x}")
}

#[derive(Default)]
pub struct MemorySpecialistStore {
    pub entries: BTreeMap<String, Value>,
}

pub struct Specialists;

impl Specialists {
    pub const HANDLERS: &'static [&'static str] = &[
        "toolReadState",
        "toolUpdateState",
        "onSessionOpened",
        "runAutoComplete",
        "migrateToV1",
    ];

    pub fn key(profile_id: &str) -> String {
        format!("specialists/{profile_id}")
    }

    pub fn load(store: &MemorySpecialistStore, profile_id: &str) -> Catalog {
        store
            .entries
            .get(&Self::key(profile_id))
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default()
    }

    pub fn save(store: &mut MemorySpecialistStore, profile_id: &str, catalog: &Catalog) {
        let val = serde_json::to_value(catalog).expect("serializable catalog");
        store.entries.insert(Self::key(profile_id), val);
    }

    pub fn create(
        store: &mut MemorySpecialistStore,
        profile_id: &str,
        id: &str,
        name: &str,
        role: &str,
        instructions: &str,
    ) -> Result<Specialist, SpecialistErr> {
        if instructions.chars().count() > MAX_INSTRUCTIONS_CHARS {
            return Err(SpecialistErr::new(
                "INVALID_INPUT",
                "instructions exceed 4096 characters",
            ));
        }
        let mut catalog = Self::load(store, profile_id);
        if catalog.specialists.iter().any(|s| s.id == id) {
            return Err(SpecialistErr::new(
                "STATE_CONFLICT",
                "specialist already exists",
            ));
        }
        let settings_json = "{}".to_owned();
        let sp = Specialist {
            id: id.to_owned(),
            profile_id: profile_id.to_owned(),
            name: name.to_owned(),
            role: role.to_owned(),
            instructions: instructions.to_owned(),
            memory: String::new(),
            memory_hash: state_hash("", &settings_json),
            settings_json,
            revision: 1,
        };
        catalog.specialists.push(sp.clone());
        Self::save(store, profile_id, &catalog);
        Ok(sp)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        store: &mut MemorySpecialistStore,
        profile_id: &str,
        id: &str,
        name: Option<&str>,
        role: Option<&str>,
        instructions: Option<&str>,
        memory: Option<&str>,
        settings_json: Option<&str>,
        expected_revision: Option<u64>,
    ) -> Result<Specialist, SpecialistErr> {
        let mut catalog = Self::load(store, profile_id);
        let sp = catalog
            .specialists
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| SpecialistErr::new("NOT_FOUND", "specialist not found"))?;
        if let Some(expected) = expected_revision
            && sp.revision != expected
        {
            return Err(SpecialistErr::new(
                "STATE_CONFLICT",
                "stale expectedRevision",
            ));
        }
        if let Some(next_name) = name {
            let trimmed = next_name.trim();
            if trimmed.is_empty() {
                return Err(SpecialistErr::new(
                    "INVALID_INPUT",
                    "specialist name cannot be empty",
                ));
            }
            sp.name = trimmed.to_owned();
        }
        if let Some(next_role) = role {
            sp.role = next_role.trim().to_owned();
        }
        if let Some(next_instructions) = instructions {
            if next_instructions.chars().count() > MAX_INSTRUCTIONS_CHARS {
                return Err(SpecialistErr::new(
                    "INVALID_INPUT",
                    "instructions exceed 4096 characters",
                ));
            }
            sp.instructions = next_instructions.to_owned();
        }
        if let Some(next_memory) = memory {
            if next_memory.chars().count() > MAX_MEMORY_CHARS {
                return Err(SpecialistErr::new(
                    "MEMORY_FULL",
                    "memory exceeds 3000 characters",
                ));
            }
            sp.memory = next_memory.to_owned();
        }
        if let Some(raw) = settings_json {
            if raw.len() > MAX_SETTINGS_JSON_CHARS {
                return Err(SpecialistErr::new(
                    "SETTINGS_INVALID_JSON",
                    "settings JSON too large",
                ));
            }
            let parsed: Value = serde_json::from_str(raw)
                .map_err(|_| SpecialistErr::new("SETTINGS_INVALID_JSON", "invalid JSON"))?;
            if !parsed.is_object() {
                return Err(SpecialistErr::new(
                    "SETTINGS_INVALID_JSON",
                    "settings must be a JSON object",
                ));
            }
            sp.settings_json = raw.to_owned();
        }
        sp.memory_hash = state_hash(&sp.memory, &sp.settings_json);
        sp.revision += 1;
        let updated = sp.clone();
        Self::save(store, profile_id, &catalog);
        Ok(updated)
    }

    pub fn delete(store: &mut MemorySpecialistStore, profile_id: &str, id: &str) -> bool {
        let mut catalog = Self::load(store, profile_id);
        let before = catalog.specialists.len();
        catalog.specialists.retain(|s| s.id != id);
        if catalog.specialists.len() == before {
            return false;
        }
        catalog.project_links.retain(|l| l.specialist_id != id);
        catalog.session_bindings.retain(|b| b.specialist_id != id);
        Self::save(store, profile_id, &catalog);
        true
    }

    pub fn link_project(
        store: &mut MemorySpecialistStore,
        profile_id: &str,
        specialist_id: &str,
        project_id: &str,
        role: ProjectRole,
    ) -> Result<ProjectLink, SpecialistErr> {
        let mut catalog = Self::load(store, profile_id);
        if !catalog.specialists.iter().any(|s| s.id == specialist_id) {
            return Err(SpecialistErr::new("NOT_FOUND", "specialist not found"));
        }
        if role == ProjectRole::Owner
            && catalog.project_links.iter().any(|l| {
                l.project_id == project_id
                    && l.role == ProjectRole::Owner
                    && l.specialist_id != specialist_id
            })
        {
            return Err(SpecialistErr::new(
                "PROJECT_ALREADY_OWNED",
                "project already has an owner specialist",
            ));
        }
        catalog
            .project_links
            .retain(|l| !(l.specialist_id == specialist_id && l.project_id == project_id));
        let link = ProjectLink {
            specialist_id: specialist_id.to_owned(),
            project_id: project_id.to_owned(),
            role,
        };
        catalog.project_links.push(link.clone());
        Self::save(store, profile_id, &catalog);
        Ok(link)
    }

    pub fn bind_session(
        store: &mut MemorySpecialistStore,
        profile_id: &str,
        specialist_id: &str,
        session_id: &str,
        project_id: Option<&str>,
    ) -> Result<SessionBinding, SpecialistErr> {
        let mut catalog = Self::load(store, profile_id);
        if !catalog.specialists.iter().any(|s| s.id == specialist_id) {
            return Err(SpecialistErr::new("NOT_FOUND", "specialist not found"));
        }
        catalog
            .session_bindings
            .retain(|b| b.session_id != session_id);
        let binding = SessionBinding {
            specialist_id: specialist_id.to_owned(),
            session_id: session_id.to_owned(),
            project_id: project_id.map(str::to_owned),
            completed: false,
        };
        catalog.session_bindings.push(binding.clone());
        Self::save(store, profile_id, &catalog);
        Ok(binding)
    }

    /// Host-bound read: resolves specialist solely from `caller_session_id`.
    pub fn tool_read_state(
        store: &MemorySpecialistStore,
        profile_id: &str,
        caller_session_id: &str,
    ) -> Result<Specialist, SpecialistErr> {
        let catalog = Self::load(store, profile_id);
        let binding = catalog
            .session_bindings
            .iter()
            .find(|b| b.session_id == caller_session_id)
            .ok_or_else(|| SpecialistErr::new("SESSION_UNBOUND", "session not bound"))?;
        catalog
            .specialists
            .into_iter()
            .find(|s| s.id == binding.specialist_id)
            .ok_or_else(|| SpecialistErr::new("NOT_FOUND", "specialist missing"))
    }

    /// Host-bound update: resolves specialist solely from `caller_session_id`.
    pub fn tool_update_state(
        store: &mut MemorySpecialistStore,
        profile_id: &str,
        caller_session_id: &str,
        append_memory: Option<&str>,
        replace_memory: Option<&str>,
        expected_hash: Option<&str>,
        settings_json: Option<&str>,
    ) -> Result<Specialist, SpecialistErr> {
        let mut catalog = Self::load(store, profile_id);
        let specialist_id = catalog
            .session_bindings
            .iter()
            .find(|b| b.session_id == caller_session_id)
            .map(|b| b.specialist_id.clone())
            .ok_or_else(|| SpecialistErr::new("SESSION_UNBOUND", "session not bound"))?;
        let sp = catalog
            .specialists
            .iter_mut()
            .find(|s| s.id == specialist_id)
            .ok_or_else(|| SpecialistErr::new("NOT_FOUND", "specialist missing"))?;

        if let Some(expected) = expected_hash
            && expected != sp.memory_hash
        {
            return Err(SpecialistErr::new("STATE_CONFLICT", "stale expectedHash"));
        }

        let next_memory = if let Some(rep) = replace_memory {
            rep.to_owned()
        } else if let Some(app) = append_memory {
            if sp.memory.is_empty() {
                app.to_owned()
            } else {
                format!("{}\n{app}", sp.memory)
            }
        } else {
            sp.memory.clone()
        };
        if next_memory.chars().count() > MAX_MEMORY_CHARS {
            return Err(SpecialistErr::new(
                "MEMORY_FULL",
                "memory exceeds 3000 characters",
            ));
        }

        let next_settings = if let Some(raw) = settings_json {
            if raw.len() > MAX_SETTINGS_JSON_CHARS {
                return Err(SpecialistErr::new(
                    "SETTINGS_INVALID_JSON",
                    "settings JSON too large",
                ));
            }
            let parsed: Value = serde_json::from_str(raw)
                .map_err(|_| SpecialistErr::new("SETTINGS_INVALID_JSON", "invalid JSON"))?;
            if !parsed.is_object() {
                return Err(SpecialistErr::new(
                    "SETTINGS_INVALID_JSON",
                    "settings must be a JSON object",
                ));
            }
            raw.to_owned()
        } else {
            sp.settings_json.clone()
        };

        sp.memory = next_memory;
        sp.settings_json = next_settings;
        sp.memory_hash = state_hash(&sp.memory, &sp.settings_json);
        sp.revision += 1;
        let result = sp.clone();
        Self::save(store, profile_id, &catalog);
        Ok(result)
    }

    pub fn prompt_contribution(
        store: &MemorySpecialistStore,
        profile_id: &str,
        session_id: &str,
    ) -> Option<String> {
        let sp = Self::tool_read_state(store, profile_id, session_id).ok()?;
        let mut out = format!("Specialist: {} ({})\n{}", sp.name, sp.role, sp.instructions);
        if !sp.memory.is_empty() {
            out.push_str("\n\nPersonal Memory:\n");
            out.push_str(&sp.memory);
        }
        Some(out.chars().take(MAX_INSTRUCTIONS_CHARS).collect())
    }

    pub fn migrate_to_v1(store: &mut MemorySpecialistStore) -> usize {
        let count = store
            .entries
            .keys()
            .filter(|k| k.starts_with("specialists/"))
            .count();
        store.entries.insert(
            "meta/data_version".to_owned(),
            json!({ "version": 1, "profiles": count }),
        );
        count
    }
}
