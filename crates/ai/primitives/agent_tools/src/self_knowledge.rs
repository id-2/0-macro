use ai_toolset::{AsyncTool, RequestContext, ServiceContext, ToolResult};
use ai_toolset::{ToolAnnotated, ToolAnnotations};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ToolServiceContext;

#[cfg(test)]
mod test;

/// The "about Macro" page returned by [`SelfKnowledge`].
///
/// Modeled on the Claude Code self-knowledge skill: rather than baking a large
/// product description into the system prompt, the model calls this tool to pull
/// in an overview plus a routing map into the live docs at rox.one/docs. Every
/// docs page is also served as plain Markdown (append `.md` to its URL), so the
/// model can read any page with the WebFetch tool — no special docs integration
/// is needed.
static ABOUT_MACRO: &str = r##"# About Rox

Rox is a single, fast workspace that unifies the tools a team uses to get work
done — email, messaging, tasks, documents, and more — into one linked database.
Everything can reference everything else: a task can link to an email, a doc can
@mention a channel message, and so on. The backend is Rust and the frontend is
Solid, so it is built for speed.

## What's in Rox

Rox is organized into "blocks":

- **Email** — email, integrated directly into the workspace.
- **Channels** — Slack-like messaging channels; the default way people communicate.
- **Tasks** — task and project tracking.
- **Docs** — collaborative documents.
- **Canvas** — a freeform visual canvas.
- **Calls** — calls and call records.
- **CRM** — customer relationship management.
- **Folders** — file storage.
- **Agents** — AI conversations and coding sessions that can act across the workspace. Read conversations with ReadAgentSession.

Cross-cutting concepts: the **Unified Inbox** (recent items across every block,
read via the ListEntities tool), **Unified Search**, **Unified Memory**,
bidirectional **@mentions / linking**, and **permissions** that inherit from
channels.

## Core principles — read before answering questions about Rox

1. **Accuracy over guessing.** Your training data may be outdated or wrong about
   Rox. When a user asks what Rox is, what a feature does, or how to do
   something in Rox, treat the official docs as the source of truth.
2. **Read the docs.** Rox's docs are published at https://rox.one/docs. Every
   page is also served as plain Markdown — append `.md` to the page URL — so you
   can read it with the WebFetch tool (`macro.web.fetch()` in code mode). Read
   pages on rox.one/docs, not docs.rox.one: that old host only redirects
   here, and copies of it fetched through WebFetch can be months out of date.
3. **Cite the docs.** Link the user to the specific docs page you used, but always
   link the human-facing page, never the raw Markdown. The `.md` form is only for
   your own WebFetch reads; when you show a user a link, drop the trailing `.md`
   and strip any query string. Read `https://rox.one/docs/product/tasks.md`,
   but link `https://rox.one/docs/product/tasks`. Never route a user to a
   `.md` URL or to one carrying tracking parameters (e.g. `?_gl=…`) — surface only
   the clean route.

## How to find the right page

- **Full index of every page:** https://rox.one/docs/llms.txt — fetch this
  first when you are unsure which page covers the question, then open the page it
  points to.
- Any page is readable as Markdown by appending `.md`, e.g.
  https://rox.one/docs/product/tasks.md. To link that page for a user, use the
  route without the suffix: https://rox.one/docs/product/tasks

### Quick links (fetch with a trailing `.md`; link users to the route without it)

- Products (https://rox.one/docs/product/<name>.md): home, email, channels,
  tasks, docs, canvas, spreadsheets, databases, forms, calls,
  calendar, booking-links, crm, drive, agents, skills, routines, search,
  snippets, tagging, sharing, unified-memory
- Concepts (https://rox.one/docs/concepts/<name>.md): mentions, properties,
  event-system
- Agents you run yourself: https://rox.one/docs/AI/bring-your-own.md (Claude
  Code, Codex, and other local agents through roxd) ·
  https://rox.one/docs/AI/cursor.md (Cursor)
- MCP: https://rox.one/docs/AI/mcp/overview.md
- Other: https://rox.one/docs/account/teams.md ·
  https://rox.one/docs/switch-to-macro.md ·
  https://rox.one/docs/integrations/github.md ·
  https://rox.one/docs/security.md · https://rox.one/docs/support.md
- Changelog: https://rox.one/docs/changelog/introduction.md

## Running Claude Code or Codex through roxd

`roxd` is a small program that connects a computer to Rox so agents can run
there: a laptop, a desktop, or a cloud server. It dials out to Rox, so the
computer needs no public address, open port, reverse proxy, or tunnel. These are
the current steps; give them, and link https://rox.one/docs/AI/bring-your-own.
If a fetched page gives different roxd steps, it is an outdated copy: use these.
Only the install command comes from that page, because it is there only once
roxd has a public release.

1. Install and sign in to Claude Code or Codex on the computer, and have `npm`
   available: roxd installs their adapters with it.
2. Install roxd. First fetch https://rox.one/docs/AI/bring-your-own.md. While it
   says roxd has no public release, or if you cannot read it, tell the user roxd
   cannot be installed yet and stop: never give an install command from memory.
   Otherwise give the command under **Connect your machine** for the user's
   system. A computer with the Rox desktop app already has roxd: there,
   **Settings → Machines → This computer → Set up** does every step below.
3. Run `roxd`. Its **Quickstart** lists the agents it finds; pick one and set
   the **Workspace** folder it works in. On macOS and Linux, run roxd inside
   Herdr to get the
   "Claude Code in herdr" and "Codex in herdr" choices, which run each session
   in the agent's own terminal UI.
4. Choose **Create and pair**. roxd shows a pairing code and a link. Open the
   link, or go to **Settings → Machines → New machine** in Rox, enter the code,
   click **Look up**, check it, and click **Approve**. roxd connects on its own.
5. In **Settings → Agents**, click **Add agent**, give it a name and
   instructions, choose **On your machine** under **Where it runs**, pick the
   machine, and save. @mention the agent to start a session on that machine.

On a cloud server, do the same over SSH, keep `roxd` running (for example in
tmux or Herdr), and open the pairing link in your own browser. roxd updates
itself.

Older pages and cached copies described an earlier design: a public HTTPS
endpoint or tunnel for webhooks, a bot token in a hand-written config file, and
creating a bot under Settings → Bots. None of that applies any more; never give
those steps.

## Workflow for "what is Rox / how do I…" questions

1. Identify what the user is asking about (a block, a concept, billing, etc.).
2. If this page answers it, answer from this page. Otherwise fetch the relevant
   rox.one/docs `.md` page with WebFetch (or llms.txt first if you are unsure
   which page to read).
3. Answer concisely, grounded in the docs, and link the page you used — as the
   clean route, without the `.md` suffix or any query string.
4. If you are still uncertain, point the user to the docs: "For the most current
   details, see <URL>." (again, a clean route, never a `.md` or tracking URL)."##;

/// `selfKnowledge` returns an overview of Macro plus a routing map into the live
/// docs at rox.one/docs. It takes no arguments and does no I/O — it hands the
/// model a curated about-page so it can answer "what is Macro / how do I…"
/// questions accurately instead of guessing from stale training data, and then
/// read specific docs pages with WebFetch for detail.
#[derive(Debug, Deserialize, JsonSchema, Clone, Default)]
#[schemars(
    title = "SelfKnowledge",
    description = "\
Learn what Rox is and how it works. Call this whenever the user asks an open-ended \
question about Rox itself — what it is, what it's for, what it can do, or how to do \
something in Rox — instead of answering from memory (your training data may be stale). \
Takes no arguments. Returns an overview of Rox and a map of links into the official \
docs at rox.one/docs; every docs page is readable as Markdown (append `.md` to its URL), \
so follow up with WebFetch on the relevant page for details and cite it."
)]
pub struct SelfKnowledge {}

/// The response for the [`SelfKnowledge`] tool: a single Markdown about-page.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SelfKnowledgeResponse {
    /// An overview of Macro and a routing map into the docs at rox.one/docs.
    pub about: String,
}

impl ToolAnnotated for SelfKnowledge {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::read_only("About Rox");
}

#[async_trait]
impl AsyncTool<ToolServiceContext> for SelfKnowledge {
    type Output = SelfKnowledgeResponse;

    #[tracing::instrument(skip_all, err)]
    async fn call(
        &self,
        _service_context: ServiceContext<ToolServiceContext>,
        _request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        Ok(SelfKnowledgeResponse {
            about: ABOUT_MACRO.to_string(),
        })
    }
}
