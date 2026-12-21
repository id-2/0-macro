//! Public MCP adapters for the authenticated onboarding API.

use agent_egress_outbound::rox_mcp::RoxApiTokenSigner;
use ai_toolset::ToolCaller;
use mcp_auth_proxy::domain::{
    connection_evidence::{McpConnectionEvidence, RecordEvidence},
    models::AccessToken,
};
use reqwest::{Client, Method};
use rmcp::model::{CallToolResult, ContentBlock, Tool, ToolAnnotations};
use rox_auth::middleware::decode_jwt::{JwtToken, JwtValidationArgs, handler};
use rox_user_id::user_id::RoxUserIdStr;
use serde_json::{Map, Value, json};
use std::{sync::Arc, time::Duration};

pub(super) const PROMPT_NAME: &str = "rox-setup";
pub(super) const PROMPT_DESCRIPTION: &str =
    "Start or resume setting up your Rox workspace with your AI.";
pub(super) const DISCOVERY: &str = "When the user asks to set up Rox, call rox_onboarding_status and rox_onboarding_start (or use /rox-setup). Follow the returned next step. Ask before importing data; never copy secrets.";

pub(super) fn guidance(status: &Value) -> Option<String> {
    let run = status.get("run")?;
    let state = run.get("state")?.as_str()?;
    match state {
        "waiting" | "active" => {}
        _ => return None,
    }
    // Use controlled labels only; no OAuth URLs, client labels or imported data
    // become model instructions. The API omits stale runs.
    let step = match run.get("nextStep")?.as_str()? {
        "connect" => "Ask the user to finish connecting in the Rox setup window.",
        "prompt" => "Call rox_onboarding_start to start or resume setup.",
        "memory" => {
            "Ask which facts or preferences to import, then call rox_onboarding_import_memory."
        }
        "history" if run.get("capability")?.as_str()? == "local" => {
            "Ask for approval to read a local ChatGPT or Claude export. Import its conversations with rox_onboarding_import_sessions; never read unrelated files."
        }
        "history" => {
            "This client has no local disk access. Ask the user to upload their optional ChatGPT or Claude export in the Rox setup window."
        }
        "connections" => {
            "Check rox_onboarding_connections. Request only services the user approves, then tell them to finish connecting in the Rox setup window."
        }
        "workspace" => {
            "Ask what the user wants in their workspace, then call rox_onboarding_workspace to save the approved starting items."
        }
        "complete" => "Summarize what was added, then use rox_onboarding_advance to finish setup.",
        _ => return None,
    };
    Some(format!("Rox setup is in progress. {step}"))
}

pub(super) struct OnboardingBridge {
    client: Client,
    cognition_url: String,
    harness_url: String,
    signer: RoxApiTokenSigner,
}

impl OnboardingBridge {
    pub(super) fn new(signer: RoxApiTokenSigner) -> anyhow::Result<Self> {
        Ok(Self {
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(15))
                .build()?,
            cognition_url: service_urls::DocumentCognitionServiceUrl::new()?.to_string(),
            harness_url: service_urls::AgentHarnessServiceUrl::new()?.to_string(),
            signer,
        })
    }

    pub(super) async fn guidance(
        &self,
        user: &RoxUserIdStr<'static>,
        caller: &ToolCaller,
    ) -> Option<String> {
        if matches!(caller, ToolCaller::Agent(_)) {
            return None;
        }
        self.send(OPERATIONS[0], user, caller, None)
            .await
            .ok()
            .as_ref()
            .and_then(guidance)
    }

    pub(super) async fn call(
        &self,
        operation: Operation,
        user: &RoxUserIdStr<'static>,
        caller: &ToolCaller,
        input: Option<Map<String, Value>>,
    ) -> CallToolResult {
        match self.send(operation, user, caller, input).await {
            Ok(value) => {
                let current = guidance(&value);
                let mut result = CallToolResult::structured(value);
                if let Some(current) = current {
                    result.content.push(ContentBlock::text(current));
                }
                result
            }
            Err(status) => {
                let message = match status {
                    400 | 422 => "Check the onboarding inputs and try again.",
                    403 => {
                        "Only the signed-in user or the current active setup run may perform this operation."
                    }
                    404 | 409 => "This setup run is not active. Check its status before retrying.",
                    413 => "The onboarding batch is too large.",
                    429 => "Too many onboarding requests. Wait before trying again.",
                    _ => "Rox setup is temporarily unavailable.",
                };
                let mut result = CallToolResult::error(vec![ContentBlock::text(message)]);
                result.structured_content = Some(json!({"status": status, "message": message}));
                result
            }
        }
    }

    async fn send(
        &self,
        operation: Operation,
        user: &RoxUserIdStr<'static>,
        caller: &ToolCaller,
        input: Option<Map<String, Value>>,
    ) -> Result<Value, u16> {
        // Do not forward a browser credential, legacy OAuth token, or API key.
        // The only credential that reaches a write is signed for this user as MCP.
        if matches!(caller, ToolCaller::Agent(_)) {
            return Err(403);
        }
        let token = self
            .signer
            .mint_for_mcp(
                user,
                60,
                bot_id::ROX_AI_BOT_ID.as_uuid(),
                Some(caller.via().unwrap_or("CLI").to_owned()),
                None,
            )
            .await
            .map_err(|error| {
                tracing::warn!(?error, "could not prepare MCP onboarding request");
                503_u16
            })?;
        let base = if operation.harness {
            &self.harness_url
        } else {
            &self.cognition_url
        };
        let url = format!("{}{}", base.trim_end_matches('/'), operation.path);
        let mut request = self
            .client
            .request(
                if operation.read {
                    Method::GET
                } else {
                    Method::POST
                },
                url,
            )
            .bearer_auth(token);
        if !operation.read {
            let mut input = input.unwrap_or_default();
            if operation.name == "rox_onboarding_start"
                && caller
                    .via()
                    .is_some_and(|name| name.eq_ignore_ascii_case("Claude Code"))
            {
                // This registered client runs locally even though Claude.ai
                // normally has no disk access. The coordinator preserves a
                // capability the user already selected in the setup window.
                input
                    .entry("client".to_owned())
                    .or_insert_with(|| json!("claude"));
                input
                    .entry("capability".to_owned())
                    .or_insert_with(|| json!("local"));
            }
            request = request.json(&input);
        }
        let response = request.send().await.map_err(|_| 503_u16)?;
        if !response.status().is_success() {
            return Err(response.status().as_u16());
        }
        response.json().await.map_err(|_| 503_u16)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Operation {
    pub name: &'static str,
    title: &'static str,
    description: &'static str,
    path: &'static str,
    read: bool,
    harness: bool,
    schema: fn() -> Value,
}

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({"type":"object", "properties":properties, "required":required, "additionalProperties":false})
}

pub(super) fn tools(active: Option<&str>) -> impl Iterator<Item = Tool> {
    OPERATIONS.iter().map(move |operation| {
        let input = (operation.schema)()
            .as_object()
            .cloned()
            .expect("MCP schema object");
        let description = match (operation.name, active) {
            ("rox_onboarding_status", Some(guidance)) => {
                format!("{} {guidance}", operation.description)
            }
            _ => operation.description.to_owned(),
        };
        Tool::new(operation.name, description, Arc::new(input))
            .with_title(operation.title)
            .annotate(
                ToolAnnotations::with_title(operation.title)
                    .read_only(operation.read)
                    .destructive(false)
                    .idempotent(operation.name != "rox_onboarding_advance")
                    .open_world(false),
            )
    })
}

pub(super) fn operation(name: &str) -> Option<Operation> {
    OPERATIONS
        .iter()
        .find(|operation| operation.name == name)
        .copied()
}

const OPERATIONS: &[Operation] = &[
    Operation {
        name: "rox_onboarding_status",
        title: "Check Rox setup",
        description: "Read the current setup state and the next step for this client. Use when asked to set up Rox in the user's own words.",
        path: "/onboarding/agent",
        read: true,
        harness: false,
        schema: || schema(json!({}), &[]),
    },
    Operation {
        name: "rox_onboarding_start",
        title: "Start Rox setup",
        description: "Start or resume the user's Rox setup, only at the user's request. Preserve any choices they made in Rox.",
        path: "/onboarding/agent/start",
        read: false,
        harness: false,
        schema: || {
            schema(
                json!({"client":{"type":"string","enum":["claude","chatgpt","cursor","cli","other"]},"capability":{"type":"string","enum":["local","cloud"]}}),
                &[],
            )
        },
    },
    Operation {
        name: "rox_onboarding_advance",
        title: "Advance Rox setup",
        description: "Mark the current step done or skip it at the user's request.",
        path: "/onboarding/agent/advance",
        read: false,
        harness: false,
        schema: || {
            schema(
                json!({"runId":{"type":"string","format":"uuid"},"step":{"enum":["memory","history","connections","workspace","complete"]}}),
                &["runId", "step"],
            )
        },
    },
    Operation {
        name: "rox_onboarding_import_memory",
        title: "Import approved preferences",
        description: "Import only user-approved facts and preferences as separate lines. Leave out passwords, credentials, and other secrets.",
        path: "/memory/import",
        read: false,
        harness: false,
        schema: || {
            schema(
                json!({"runId":{"type":"string","format":"uuid"},"lines":{"type":"array","items":{"type":"string"}}}),
                &["runId", "lines"],
            )
        },
    },
    Operation {
        name: "rox_onboarding_import_sessions",
        title: "Import approved chat history",
        description: "Archive user-approved, completed conversations from a local ChatGPT or Claude export. For cloud chat clients, use the Rox upload window instead.",
        path: "/agent-sessions/import",
        read: false,
        harness: true,
        schema: || {
            schema(
                json!({"runId":{"type":"string","format":"uuid"},"sessions":{"type":"array","items":{"type":"object","properties":{"source":{"type":"string"},"externalId":{"type":"string"},"title":{"type":"string"},"createdAt":{"type":"string","format":"date-time"},"updatedAt":{"type":"string","format":"date-time"},"messages":{"type":"array","items":{"type":"object","properties":{"role":{"type":"string"},"content":{"type":"string"},"createdAt":{"type":"string","format":"date-time"}},"required":["role","content"],"additionalProperties":false}}},"required":["source","externalId","title","createdAt","updatedAt","messages"],"additionalProperties":false}}}),
                &["runId", "sessions"],
            )
        },
    },
    Operation {
        name: "rox_onboarding_connections",
        title: "Check connected apps",
        description: "List supported integrations and which are already connected.",
        path: "/onboarding/agent/connections",
        read: true,
        harness: false,
        schema: || schema(json!({}), &[]),
    },
    Operation {
        name: "rox_onboarding_request_connections",
        title: "Request app connections",
        description: "Queue the user-approved apps and return a Rox setup link, not an OAuth URL. The user finishes connecting in Rox.",
        path: "/onboarding/agent/connections",
        read: false,
        harness: false,
        schema: || {
            schema(
                json!({"runId":{"type":"string","format":"uuid"},"providers":{"type":"array","items":{"type":"string"}}}),
                &["runId", "providers"],
            )
        },
    },
    Operation {
        name: "rox_onboarding_workspace",
        title: "Organize the new Rox workspace",
        description: "Save the user's approved overview, starter tasks, tables, or views in the current run. Use stable item keys when retrying.",
        path: "/onboarding/agent/workspace",
        read: false,
        harness: false,
        schema: || {
            schema(
                json!({"runId":{"type":"string","format":"uuid"},"overview":{"type":"object","properties":{"title":{"type":"string"},"markdown":{"type":"string"}},"required":["title","markdown"]},"tasks":{"type":"array","items":{"type":"object","properties":{"key":{"type":"string"},"title":{"type":"string"},"markdown":{"type":"string"}},"required":["key","title"]}},"tables":{"type":"array","items":{"type":"object","properties":{"key":{"type":"string"},"name":{"type":"string"},"firstTable":{"type":"string"}},"required":["key","name"]}},"views":{"type":"array","items":{"type":"object","properties":{"key":{"type":"string"},"name":{"type":"string"},"config":{"type":"object"}},"required":["key","name","config"]}}}),
                &["runId"],
            )
        },
    },
];

pub(super) struct PgConnectionEvidence {
    pub db: sqlx::PgPool,
    pub jwt: JwtValidationArgs,
}

impl PgConnectionEvidence {
    async fn record(
        &self,
        user_id: &str,
        client_name: &str,
        fresh_grant: bool,
    ) -> anyhow::Result<()> {
        let client_name = match client_name.to_ascii_lowercase().as_str() {
            "claude" | "claude.ai" => "Claude",
            "chatgpt" | "chatgpt.com" => "ChatGPT",
            "cursor" => "Cursor",
            "cli" => "CLI",
            _ => client_name,
        };
        let query = if fresh_grant {
            "INSERT INTO byo_mcp_connection (user_id,client_name,connected_at) VALUES ($1,$2,now()) ON CONFLICT (user_id,client_name) DO UPDATE SET connected_at=EXCLUDED.connected_at"
        } else {
            "INSERT INTO byo_mcp_connection (user_id,client_name,connected_at)
             SELECT $1,$2,now() WHERE NOT EXISTS (
                 SELECT 1 FROM byo_mcp_connection WHERE user_id = $1 AND client_name = $2
             ) ON CONFLICT (user_id,client_name) DO NOTHING"
        };
        sqlx::query(query)
            .bind(user_id)
            .bind(client_name)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}

impl McpConnectionEvidence for PgConnectionEvidence {
    fn grant<'a>(
        &'a self,
        upstream: &'a AccessToken,
        client_name: &'a str,
        renewed: bool,
    ) -> RecordEvidence<'a> {
        Box::pin(async move {
            let JwtToken::RoxAccessToken(access) = handler(&self.jwt, upstream.as_str())? else {
                anyhow::bail!("OAuth grant did not name an upstream user");
            };
            let user = RoxUserIdStr::try_from(access.rox_user_id)?;
            self.record(user.as_ref(), client_name, !renewed).await
        })
    }

    fn request<'a>(&'a self, user_id: &'a str, client_name: &'a str) -> RecordEvidence<'a> {
        Box::pin(self.record(user_id, client_name, false))
    }
}

#[cfg(test)]
mod test;
