// Author surface of @rox-one/extension-sdk, v0.2. Types, `checkCompatibility`, plus
// `defineExtension`, which returns its argument. Manifest types come from
// ./generated/manifest.ts, the specta output of crates/extension_manifest;
// nothing here restates them.

import type {
  Capability,
  ComposerRole,
  ContributionKind,
  CssTokenName,
  DocumentCapability,
  DocumentFormat,
  ExtensionManifest,
  ObjectType,
  PackageId,
  SidebarTarget,
  SlotId,
  StyleSlotTarget,
} from './generated/manifest';

export type { CompatibilityProblem, HostApi } from './compatibility';

export {
  CURRENT_HOST_API,
  checkCompatibility,
  HOST_FEATURES,
  MANIFEST_FORMAT,
  SDK_VERSION,
} from './compatibility';
export type * from './generated/manifest';

/** A registration the host removes on deactivation. Calling it twice is safe. */
export type Dispose = () => void;

/** Codes a host call can fail with. The same codes reach audit rows and `error_<code>` messages. */
export type CallErrorCode =
  | 'permission_denied'
  | 'permission_revoked'
  | 'quota_exceeded'
  | 'deactivated'
  | 'host_unavailable'
  | 'invalid_input'
  | 'not_found'
  | 'forbidden'
  | 'catalog_untrusted'
  | 'catalog_stale';

/** The shape of a refused host call. `capability` names what the package lacks. */
export interface CallError {
  readonly name: 'ExtensionError';
  readonly code: CallErrorCode;
  readonly capability?: Capability;
  readonly message: string;
}

/** A reference to a workspace object. The host mints it; a package never builds one from an id. */
export interface ObjectRef<T extends ObjectType = ObjectType> {
  readonly type: T;
  readonly id: string;
  readonly title: string;
}

/** Identity the host established for this activation. Request parameters never replace it. */
export interface ActivationContext {
  readonly packageId: PackageId;
  readonly version: string;
  readonly profileId: string;
  readonly installId: string;
  readonly locale: string;
  /** Aborted when the extension is disabled, updated, removed or loses a required capability. */
  readonly signal: AbortSignal;
}

export type SettingValue =
  | string
  | number
  | boolean
  | null
  | SettingValue[]
  | { [key: string]: SettingValue };

export interface Settings {
  get<T extends SettingValue = SettingValue>(key: string): T;
  /** Persists a declared setting value for this install. Refuses undeclared keys with `invalid_input`. */
  set(key: string, value: SettingValue): Promise<void>;
  onChange(listener: (key: string) => void): Dispose;
}

/** Package data of (profile, package). One value holds at most 256 KiB; a key at most 256 characters. */
export interface Storage {
  get<T = unknown>(
    key: string
  ): Promise<{ value: T; revision: number } | undefined>;
  /** With `ifRevision`, refuses with `invalid_input` when the stored revision differs. */
  set(
    key: string,
    value: unknown,
    options?: { ifRevision?: number }
  ): Promise<{ revision: number }>;
  delete(key: string): Promise<void>;
  list(options?: { prefix?: string; limit?: number }): Promise<string[]>;
}

export interface Permissions {
  has(capability: Capability): boolean;
  onChange(listener: () => void): Dispose;
}

export interface Log {
  info(code: string, fields?: Record<string, string | number | boolean>): void;
  warn(code: string, fields?: Record<string, string | number | boolean>): void;
  error(code: string, fields?: Record<string, string | number | boolean>): void;
}

export interface HostUi {
  /** Opens a panel contribution of this package, optionally on an object. */
  open(contributionId: string, target?: ObjectRef): Promise<void>;
  toast(messageKey: string, values?: Record<string, string | number>): void;
  /** Looks up a message of the package namespace. */
  t(messageKey: string, values?: Record<string, string | number>): string;
  /**
   * `ui.split`: opens `target` in a split next to the pane that shows `beside`.
   * Both refs must come from the host.
   */
  openBeside(target: ObjectRef, beside: ObjectRef): Promise<void>;
}

export interface TaskSnapshot {
  readonly ref: ObjectRef<'task'>;
  readonly status: string;
  readonly assigneeId?: string;
}

export interface SessionSnapshot {
  readonly ref: ObjectRef<'agent-session'>;
  readonly status: string;
  readonly taskId?: string;
  readonly actingSessionId?: string;
}

/** A session plan, through the host projection. Never the raw log. */
export interface SessionPlan {
  readonly sessionId: string;
  readonly turn: number;
  readonly entries: readonly {
    readonly key: string;
    readonly title: string;
    readonly status: string;
  }[];
}

/** Allowlisted, secret-scrubbed journal entry returned by `sessions.journal` (contract section 19). */
export interface ProjectedJournalEntry {
  readonly entryId: string;
  readonly at: string;
  readonly turn: number;
  readonly kind:
    | 'user_prompt'
    | 'agent_message'
    | 'agent_thought'
    | 'plan'
    | 'tool_call'
    | 'tool_result'
    | 'permission'
    | 'elicitation'
    | 'lifecycle';
  readonly toolCallId?: string;
  readonly parentToolCallId?: string;
  readonly toolName?: string;
  readonly toolKind?: string;
  readonly status?: string;
  readonly text?: string;
  readonly planEntries?: readonly {
    readonly key: string;
    readonly title: string;
    readonly status: string;
  }[];
  readonly attachments?: readonly {
    readonly name: string;
    readonly mime: string;
    readonly bytes: number;
  }[];
  readonly redactions?: Readonly<Record<string, number>>;
}

export interface SessionSearchResponse {
  readonly hits: readonly {
    readonly sessionId: string;
    readonly title: string;
    readonly turn: number;
    readonly snippet: string;
  }[];
  readonly total: number;
  readonly suggestions: readonly string[];
}

export type SessionShareMode = 'read_only' | 'fork' | 'write';

export interface DocumentSnapshot {
  readonly documentId: string;
  readonly projectId?: string;
  readonly teamId?: string;
  readonly title: string;
  readonly markdown: string;
  /** The document's version; pass it back as `expectedRevision` to write. */
  readonly revision: string;
}

export interface MemoryEntry {
  readonly entryId: string;
  readonly projectId: string;
  readonly key: string;
  readonly content: string;
  readonly revision: number;
}

export interface AttachmentPayload {
  readonly attachmentId: string;
  readonly name: string;
  readonly mime: string;
  readonly totalBytes: number;
  readonly contentBase64: string;
}

export interface RuntimeStatusView {
  readonly harnessId: string;
  readonly label: string;
  readonly online: boolean;
  readonly accepts: readonly string[];
  readonly activeSessions: number;
}

export interface ConnectionSummary {
  readonly slug: string;
  readonly provider: string;
  readonly enabled: boolean;
  readonly status: string;
}

export type SecretInjection =
  | { readonly kind: 'bearerHeader' }
  | {
      readonly kind: 'customHeader';
      readonly name: string;
      readonly prefix?: string;
    }
  | { readonly kind: 'basicAuth'; readonly username: string }
  | {
      readonly kind: 'hmacSha256Header';
      readonly name: string;
      readonly prefix?: string;
    };

export interface SecretHttpResponse {
  readonly status: number;
  readonly headers: Readonly<Record<string, string>>;
  readonly body: string;
  readonly redactions: number;
}

export interface CuratorDraftRecord {
  readonly draftId: string;
  readonly sourceCatalogId: string;
  readonly sourceUrl: string;
  readonly packageId: string;
  readonly version: string;
  readonly state: 'draft' | 'dismissed';
  readonly installable: false;
}

/** Typed host calls (v0.2). Each is checked by the broker against one capability. */
export interface HostData {
  tasks: {
    /** `tasks.read` */
    get(taskId: string): Promise<TaskSnapshot>;
    /** `tasks.read` */
    list(filter?: {
      projectId?: string;
      limit?: number;
    }): Promise<TaskSnapshot[]>;
    /** `tasks.write`: status only (`not started`, `in progress`, `in review`, `completed`, `canceled`). */
    update(taskId: string, change: { status: string }): Promise<TaskSnapshot>;
  };
  sessions: {
    /** `sessions.read` */
    get(sessionId: string): Promise<SessionSnapshot>;
    /** `sessions.read` */
    list(filter?: {
      taskId?: string;
      parentSessionId?: string;
      limit?: number;
    }): Promise<SessionSnapshot[]>;
    /** `sessions.read` */
    plan(sessionId: string): Promise<SessionPlan>;
    /**
     * `sessions.read`: allowlisted, secret-scrubbed journal projection, oldest
     * entry first. Returns the newest `limit` entries (at most 500), or with
     * `afterEntryId` the ones that follow it. A page may hold fewer; it is
     * empty only at the end of the journal.
     */
    journal(
      sessionId: string,
      options?: { afterEntryId?: string; limit?: number }
    ): Promise<ProjectedJournalEntry[]>;
    /** `sessions.read`: ACL- and grant-scoped search over redacted projections. */
    search(request: {
      query: string;
      limit?: number;
      includeSuggestions?: boolean;
    }): Promise<SessionSearchResponse>;
    /** `sessions.start`: one agent run; `idempotencyKey` is the event or call id. */
    start(request: {
      agentId: string;
      taskId?: string;
      instructions?: string;
      idempotencyKey: string;
    }): Promise<SessionSnapshot>;
    /** `sessions.read` + `sessions.start`: fork history up to a turn with `acting_session_id` lineage. */
    fork(request: {
      sourceSessionId: string;
      teamId: string;
      upToTurn?: number;
      title?: string;
    }): Promise<{
      sessionId: string;
      actingSessionId: string;
      copiedTurns: number;
    }>;
    /** `sessions.start`: import validated conversation archive with zip-slip/size limits. */
    import(request: {
      teamId: string;
      title: string;
      compressedBytes: number;
      archiveEntries: readonly {
        path: string;
        uncompressedBytes: number;
        isLink?: boolean;
      }[];
      turns: readonly { role: 'user' | 'assistant'; text: string }[];
    }): Promise<{ sessionId: string; importedTurns: number }>;
    /** `sessions.write`: one validated input into a session the caller can edit. */
    submit(request: {
      sessionId: string;
      turn: number;
      cardId: string;
      value: unknown;
    }): Promise<void>;
    /** `sessions.write`: rename a session. */
    rename(request: { sessionId: string; title: string }): Promise<void>;
    /** `sessions.link`: link a session to a task. */
    setTask(request: {
      sessionId: string;
      taskId: string | null;
    }): Promise<void>;
    /** `sessions.share`: grant or update session sharing via `entity_access` (non-escalating). */
    share(request: {
      sessionId: string;
      granteeUserId: string;
      mode: SessionShareMode;
    }): Promise<{
      sessionId: string;
      granteeUserId: string;
      mode: SessionShareMode;
    }>;
    /** `sessions.share`: revoke an existing session share via `entity_access`. */
    revokeShare(request: {
      sessionId: string;
      granteeUserId: string;
    }): Promise<boolean>;
    /** `usage.read`: per-session cost aggregate. */
    cost(
      sessionId: string,
      options?: { includeChildren?: boolean }
    ): Promise<{ total: number; currency: string; rows: number }>;
  };
  documents: {
    /** `documents.read` */
    read(documentId: string): Promise<DocumentSnapshot>;
    /** `documents.write`: only while the document is still at `expectedRevision`. */
    write(request: {
      documentId: string;
      markdown: string;
      expectedRevision: string;
    }): Promise<DocumentSnapshot>;
  };
  memory: {
    /** `memory.read`: strictly project-scoped. */
    read(projectId: string, query?: string): Promise<MemoryEntry[]>;
    /** `memory.write`: strictly project-scoped. */
    write(request: {
      projectId: string;
      key: string;
      content: string;
    }): Promise<MemoryEntry>;
  };
  attachments: {
    /** `attachments.read`: ACL-checked, byte-capped attachment read. */
    read(
      attachmentId: string,
      options?: { maxBytes?: number }
    ): Promise<AttachmentPayload>;
  };
  runtimes: {
    /** `runtimes.read`: credential-free runtime status projection. */
    status(teamId: string): Promise<RuntimeStatusView[]>;
  };
  connections: {
    /** `connections.use`: call an allowlisted remote MCP tool. */
    call(request: {
      connection: string;
      tool: string;
      args?: Record<string, unknown>;
    }): Promise<unknown>;
    /** `connections.manage`: credential-free connection inspection/toggle/test/disconnect. */
    manage(
      action:
        | { action: 'inspect'; slug: string }
        | { action: 'setEnabled'; slug: string; enabled: boolean }
        | { action: 'test'; slug: string }
        | { action: 'disconnect'; slug: string }
    ): Promise<ConnectionSummary>;
  };
  network: {
    /** `network.connect`: HTTPS egress to grant-allowlisted hosts only (SSRF-guarded). */
    connect(request: {
      method: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE' | 'HEAD';
      url: string;
      headers?: Record<string, string>;
      body?: string;
      timeoutMs?: number;
      maxResponseBytes?: number;
      followAllowlistedRedirects?: boolean;
    }): Promise<{
      status: number;
      headers: Readonly<Record<string, string>>;
      body: string;
    }>;
  };
  secrets: {
    /**
     * `secrets.use`: pass an opaque `secretRef`; trusted host injects credential only to
     * allowlisted HTTPS host and scrubs any echoed secret bytes from response.
     */
    use(request: {
      secretRef: string;
      operation: string;
      method: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE';
      url: string;
      headers?: Record<string, string>;
      body?: string;
      injection: SecretInjection;
      timeoutMs?: number;
      maxResponseBytes?: number;
    }): Promise<SecretHttpResponse>;
  };
  curator: {
    /** `catalog.propose`: propose draft entries from a verified external index (never publishes). */
    proposeDraft(request: {
      sourceUrl: string;
      indexJson: string;
      signature: unknown;
      trustRoots: unknown;
      packageId?: string;
    }): Promise<{ drafts: readonly CuratorDraftRecord[]; published: false }>;
  };
  dictation: {
    /** `dictation.transcribe`: submit audio to `/extensions/dictation/transcribe`. */
    transcribe(request: {
      mimeType:
        | 'audio/webm'
        | 'audio/wav'
        | 'audio/ogg'
        | 'audio/mpeg'
        | 'audio/mp4';
      audioBase64: string;
      language?: string;
      durationSeconds?: number;
    }): Promise<{ text: string; language: string; durationMs: number }>;
  };
  messages: {
    /** `messages.write` */
    post(request: {
      discussionId: string;
      markdown: string;
      idempotencyKey: string;
    }): Promise<{ messageId: string }>;
  };
  model: {
    /** `model.call`: the session's selected model, bounded by limits. */
    complete(request: {
      sessionId: string;
      prompt: string;
      maxResponseBytes?: number;
    }): Promise<{ text: string }>;
  };
}

export interface Host {
  readonly context: ActivationContext;
  readonly ui: HostUi;
  readonly data: HostData;
  readonly storage: Storage;
  readonly permissions: Permissions;
  readonly settings: Settings;
  readonly log: Log;
  /**
   * Host feature `taskRuns`: runs of this package's `backgroundTask`s started
   * on demand. Present in the app's in-process host; a Worker sandbox host and
   * the test host leave it out.
   */
  readonly tasks?: HostTasks;
  /**
   * Host feature `documentCreate`: new documents of the file types this
   * package's `documentProvider` declares with `create`. Present in the app's
   * in-process host; a Worker sandbox host and the test host leave it out.
   */
  readonly documents?: HostDocuments;
}

export interface HostDocuments {
  /**
   * `documents.write`: a new document named `name` holding `bytes`, of a file
   * type a `documentProvider` of this package declares with `create`. Resolves
   * the new document's ref, which `ui.openBeside` accepts.
   */
  create(request: {
    name: string;
    fileType: string;
    bytes: Uint8Array;
  }): Promise<ObjectRef<'document'>>;
}

/** Where one on-demand `backgroundTask` run is. `progress` is 0 to 1. */
export type TaskRunState =
  | {
      readonly status: 'running';
      readonly progress?: number;
      readonly label?: string;
    }
  | { readonly status: 'done'; readonly result: unknown }
  | { readonly status: 'failed'; readonly reason: TaskRunFailure }
  | { readonly status: 'cancelled' };

/** Why a run failed: no such task or handler, a missing grant, its time limit, or a throw. */
export type TaskRunFailure = 'not_found' | 'forbidden' | 'timeout' | 'threw';

export interface TaskRun {
  readonly runId: string;
  /** The caller's key, such as a chat card's `callId`. */
  readonly key: string;
  readonly taskId: string;
  readonly state: TaskRunState;
}

/**
 * On-demand runs of the package's `backgroundTask` contributions. A run lives
 * in the app, not in the view that started it: a chat card that unmounts and
 * mounts again with the same key finds its run, still running or finished.
 * A run is limited by `limits.backgroundTaskTimeoutMs` (at most 120 s), not by
 * the tool-call limit. Only a task declared with `runsOn: "web"` (and the
 * `taskRuns` host feature) starts; its handler is in the web module. Any other
 * task fails with `not_found`.
 * Turning the package off cancels its runs and forgets their results. Runs are
 * kept in the open tab only: a reload loses them. Cancel aborts `signal`; host
 * calls already sent are not recalled, so a handler checks `signal` between steps.
 */
export interface HostTasks {
  /**
   * Starts `taskId` with `input` once per `key`. While a run of `key` is
   * running or done, returns it instead; a failed or cancelled one starts again.
   * Throws `deactivated` once the package is off.
   */
  start(taskId: string, key: string, input?: unknown): TaskRun;
  get(key: string): TaskRun | undefined;
  /** Called on every state change of `key`, including a later start. Returns the unsubscribe. */
  watch(key: string, listener: (run: TaskRun) => void): () => void;
  /** Aborts the run's `signal` and marks it cancelled. */
  cancel(key: string): void;
}

/** Delivered at least once. `eventId` is stable across redelivery: a handler must be safe to repeat. */
export interface HostEvent<Payload = Record<string, unknown>> {
  readonly eventId: string;
  readonly name: string;
  readonly occurredAt: string;
  readonly subject?: ObjectRef;
  readonly payload: Payload;
}

/** What a rendered contribution receives. The host owns the mount and removes it. */
export interface ComponentProps {
  readonly host: Host;
  readonly target?: ObjectRef;
}

/** A Solid component. Typed loosely so the SDK does not depend on solid-js. */
export type Component<Props> = (props: Props) => unknown;

export interface ChatCardProps<Result = unknown, Answer = unknown>
  extends ComponentProps {
  readonly callId: string;
  /**
   * The key for this card's `Host.tasks` runs: unique across chats, while
   * `callId` is unique within one chat only. The host's progress line follows
   * the run under this key. Set by hosts with the `taskRuns` feature.
   */
  readonly taskKey?: string;
  readonly result: Result;
  /** Present when the card declares `answerSchema`. The host validates and delivers the value once. */
  readonly submit?: (answer: Answer) => Promise<void>;
}

/** Redacted view passed to `beforeToolCallAdvisor` hooks (never contains raw secrets). */
export interface RedactedToolCallView {
  readonly sessionId: string;
  readonly toolName: string;
  readonly restricted: boolean;
  readonly redactedArgsPreview?: string;
}

/** Strictly advisory verdict; can narrow or recommend hold, never overrides host policy Deny. */
export type AdvisoryVerdict =
  | { readonly kind: 'pass' }
  | {
      readonly kind: 'warn';
      readonly note: string;
      readonly riskLevel: 'low' | 'medium' | 'high';
    }
  | {
      readonly kind: 'recommendHold';
      readonly reason: string;
      readonly riskLevel: 'low' | 'medium' | 'high';
    }
  | {
      readonly kind: 'recommendNarrow';
      readonly reason: string;
      readonly suggestedScope: string;
    };

/** Projection returned by a `sidebarGroup` provider (B08/B16). */
export interface SidebarGroupEntry {
  readonly id: string;
  readonly label: string;
  readonly itemIds: readonly string[];
  readonly icon?: string;
  readonly badgeCount?: number;
  readonly collapsed?: boolean;
}

export interface SidebarGroupProjection {
  readonly groups: readonly SidebarGroupEntry[];
  readonly bulkActions?: readonly {
    readonly id: string;
    readonly label: string;
    readonly destructive?: boolean;
    readonly run: (itemIds: readonly string[]) => void | Promise<void>;
  }[];
}

/**
 * The props of each `slot` place: a frozen, read-only snapshot. Places
 * without host data (`status-bar-item`, `app-overlay`) carry none.
 */
export interface SlotPropsMap {
  readonly 'object-header-badge': { readonly target: ObjectRef };
  readonly 'entity-row-badge': { readonly target: ObjectRef };
  readonly 'pane-header-action': { readonly target: ObjectRef };
  readonly 'pane-inspector-section': { readonly target: ObjectRef };
  readonly 'chat-message-footer': {
    readonly sessionId: string;
    readonly messageId: string;
    readonly role: 'user' | 'assistant';
  };
  readonly 'composer-accessory': { readonly sessionId?: string };
  readonly 'status-bar-item': Record<string, never>;
  readonly 'app-overlay': Record<string, never>;
  readonly 'chat-code-block': {
    readonly language: string;
    readonly code: string;
  };
  readonly 'document-preview': {
    readonly target: ObjectRef<'document'>;
    readonly documentType: string;
  };
  readonly 'task-card': { readonly target: ObjectRef<'task'> };
  readonly 'chat-message-action': MessagePlaceProps;
  readonly 'chat-message-meta': MessagePlaceProps;
  readonly 'tool-result-view': {
    readonly sessionId: string;
    readonly callId: string;
    /** The tool name as the qualifier spells it: lower case, `-` for any other character. */
    readonly toolName: string;
    readonly input: unknown;
    readonly output: unknown;
    readonly error?: string;
  };
  /** Shown beside a pending approval. The host keeps the decision buttons. */
  readonly 'approval-detail': {
    readonly sessionId?: string;
    readonly requestId: string;
    readonly toolName?: string;
    readonly summary: string;
  };
  readonly 'home-section': Record<string, never>;
  readonly 'settings-section': Record<string, never>;
  readonly 'session-row-status': SessionRowProps;
  readonly 'session-row-action': SessionRowProps;
  readonly 'message-directive': {
    readonly name: string;
    readonly attrs: Readonly<Record<string, string>>;
    readonly raw: string;
  };
  readonly 'diff-renderer': {
    readonly path: string;
    readonly patch: string;
    readonly diffStyle: 'split' | 'unified';
  };
  readonly 'browser-toolbar-action': {
    readonly targetUrl?: string;
    readonly blockId?: string;
  };
  readonly 'pending-interaction': {
    readonly sessionId?: string;
    readonly requestId: string;
    readonly kind: string;
    readonly toolName?: string;
    readonly summary: string;
  };
  readonly 'sidebar-footer-disclosure': Record<string, never>;
  readonly 'provider-icon': {
    readonly provider: string;
    readonly model?: string;
    readonly class?: string;
  };
  readonly 'thread-header-row': {
    readonly conversation: 'agent' | 'channel';
    readonly conversationId: string;
  };
  readonly 'composer-send-menu': {
    readonly sessionId?: string;
    readonly conversation: 'agent' | 'channel';
  };
}

/** One props type for a message in a channel and in agent chat. */
export interface MessagePlaceProps {
  readonly conversation: 'channel' | 'agent';
  /** The channel id or the agent session id. */
  readonly conversationId: string;
  readonly messageId: string;
  readonly authorId?: string;
}

/** A session row in the sidebar. */
export interface SessionRowProps {
  readonly sessionId: string;
  readonly state: string;
}

/**
 * One row a `composerSource` returns. The host inserts it: a link stays a
 * readable Markdown link after the package is gone.
 */
export interface ComposerSourceRow {
  readonly id: string;
  readonly label: string;
  readonly detail?: string;
  /** What the host inserts. A banner row inserts nothing. */
  readonly insert?:
    | { readonly kind: 'link'; readonly href: string }
    | { readonly kind: 'text'; readonly text: string };
}

/** What a `composerSource` handler receives. */
export interface ComposerSourceRequest {
  readonly role: ComposerRole;
  /** What the user typed after the trigger; empty for `plus` and `banner`. */
  readonly query: string;
  readonly sessionId?: string;
}

/** The stored file of the document a `documentProvider` opens. */
export interface DocumentFile {
  /** The latest version's bytes and its version id. */
  read(): Promise<{ readonly bytes: ArrayBuffer; readonly version: number }>;
}

/** What a write did: the new version id, or the latest one when nothing was written. */
export type DocumentFileWrite =
  | { readonly saved: number }
  | { readonly conflict: number };

/** The stored file of a document opened in `edit` mode. */
export interface WritableDocumentFile extends DocumentFile {
  /**
   * Stores `bytes` as the document's newest version only while the document
   * is still at `expectedVersion`. Otherwise nothing is written and the
   * result names the latest version: read it, bring the changes in, write again.
   */
  write(bytes: Uint8Array, expectedVersion: number): Promise<DocumentFileWrite>;
}

/**
 * What a `documentProvider` component receives. The host keeps the document's
 * id, name, sharing and the download of its original; the component shows the
 * content, and in `edit` mode saves it.
 */
export type DocumentProviderProps = ComponentProps & {
  readonly target: ObjectRef<'document'>;
  readonly name: string;
  /** The declared format the document matched. */
  readonly format: DocumentFormat;
  /** Every capability the contribution declares. */
  readonly capabilities: readonly DocumentCapability[];
} & (
    | { readonly mode: 'preview'; readonly file: DocumentFile }
    /** Only when the person may edit the document and the package holds `documents.write`. */
    | { readonly mode: 'edit'; readonly file: WritableDocumentFile }
  );

/** What a `slot` component receives for its place. */
export type SlotProps<S extends SlotId = SlotId> = ComponentProps & {
  readonly slot: S;
  readonly props: Readonly<SlotPropsMap[S]>;
};

export type PanelHandler = Component<ComponentProps>;
export type SlotHandler = Component<SlotProps>;
export type SettingsPageHandler = Component<ComponentProps>;
export type ChatCardHandler = Component<ChatCardProps>;
export type DocumentProviderHandler = Component<DocumentProviderProps>;
export type CommandHandler = (host: Host) => void | Promise<void>;
export type ObjectActionHandler = (
  host: Host,
  objects: ObjectRef[]
) => void | Promise<void>;
export type EventHandler<Payload = Record<string, unknown>> = (
  host: Host,
  event: HostEvent<Payload>
) => void | Promise<void>;
/** Must be safe to repeat for the same `callId`. */
export type AgentToolHandler<Input = unknown, Output = unknown> = (
  host: Host,
  call: { callId: string; input: Input; signal: AbortSignal }
) => Promise<Output>;
/**
 * A scheduled run has no `input`; an on-demand run (`Host.tasks.start`) has the
 * caller's input and `progress`, and its resolved value is the run's result.
 */
export type BackgroundTaskHandler = (
  host: Host,
  run: {
    runId: string;
    signal: AbortSignal;
    input?: unknown;
    progress?: (fraction: number, label?: string) => void;
  }
) => Promise<unknown>;
export type MigrationHandler = (
  host: Host,
  step: { fromDataVersion: number; toDataVersion: number }
) => Promise<void>;
export type BeforeToolCallAdvisorHandler = (
  host: Host,
  view: RedactedToolCallView
) => AdvisoryVerdict | Promise<AdvisoryVerdict>;
export type StyleSlotHandler = (
  host: Host,
  context: { readonly slot: StyleSlotTarget }
) => Partial<Record<CssTokenName, string>>;
/** Answers within 300 ms with at most 20 rows, or the menu shows an error row. */
export type ComposerSourceHandler = (
  host: Host,
  request: ComposerSourceRequest
) => readonly ComposerSourceRow[] | Promise<readonly ComposerSourceRow[]>;
export type SidebarGroupHandler = (
  host: Host,
  context: {
    readonly target: SidebarTarget;
    readonly items: readonly ObjectRef[];
  }
) => SidebarGroupProjection | Promise<SidebarGroupProjection>;

export type Handler =
  | PanelHandler
  | SettingsPageHandler
  | ChatCardHandler
  | CommandHandler
  | ObjectActionHandler
  | EventHandler
  | AgentToolHandler
  | BackgroundTaskHandler
  | MigrationHandler
  | BeforeToolCallAdvisorHandler
  | StyleSlotHandler
  | SidebarGroupHandler
  | SlotHandler
  | ComposerSourceHandler
  | DocumentProviderHandler;

/** The handler type a contribution kind takes. */
export type HandlerFor<C> = C extends { kind: 'panel' }
  ? PanelHandler
  : C extends { kind: 'objectAction' }
    ? ObjectActionHandler
    : C extends { kind: 'command' }
      ? CommandHandler
      : C extends { kind: 'settingsPage' }
        ? SettingsPageHandler
        : C extends { kind: 'chatCard' }
          ? ChatCardHandler
          : C extends { kind: 'eventHandler' }
            ? EventHandler
            : C extends { kind: 'agentTool' }
              ? AgentToolHandler
              : C extends { kind: 'backgroundTask' }
                ? BackgroundTaskHandler
                : C extends { kind: 'beforeToolCallAdvisor' }
                  ? BeforeToolCallAdvisorHandler
                  : C extends { kind: 'styleSlot' }
                    ? StyleSlotHandler
                    : C extends { kind: 'sidebarGroup' }
                      ? SidebarGroupHandler
                      : C extends { kind: 'slot' }
                        ? SlotHandler
                        : C extends { kind: 'composerSource' }
                          ? ComposerSourceHandler
                          : C extends { kind: 'documentProvider' }
                            ? DocumentProviderHandler
                            : Handler;

export type ModuleSide = 'web' | 'server' | 'all';

type MigrationNames<M> = M extends {
  migrations: readonly { handler: infer H extends string }[];
}
  ? H
  : never;

type WebContributionOf<C> = C extends
  | { kind: 'panel' }
  | { kind: 'objectAction' }
  | { kind: 'command' }
  | { kind: 'settingsPage' }
  | { kind: 'chatCard'; render: 'component' }
  | { kind: 'styleSlot' }
  | { kind: 'sidebarGroup' }
  | { kind: 'slot' }
  | { kind: 'composerSource' }
  | { kind: 'documentProvider' }
  | { kind: 'eventHandler'; runsOn: 'web' }
  | { kind: 'backgroundTask'; runsOn: 'web' }
  ? C
  : never;

type ServerContributionOf<C> = C extends
  | { kind: 'agentTool' }
  | { kind: 'backgroundTask'; runsOn?: 'server' }
  | { kind: 'executorAdapter' }
  | { kind: 'beforeToolCallAdvisor' }
  | { kind: 'eventHandler'; runsOn: 'server' | 'executor' }
  ? C
  : never;

type SideContributionOf<C, Side extends ModuleSide> = Side extends 'web'
  ? WebContributionOf<C>
  : Side extends 'server'
    ? ServerContributionOf<C>
    : C;

/** The handler names of a manifest on `Side` (`web`, `server`, or `all`). */
export type HandlerNamesFor<M, Side extends ModuleSide = 'web'> = M extends {
  contributions: readonly (infer C)[];
}
  ?
      | (SideContributionOf<C, Side> extends { handler: infer H extends string }
          ? H
          : never)
      | (Side extends 'web' ? never : MigrationNames<M>)
  : string;

/** The handler name of every contribution and migration of a manifest typed `as const`. */
export type HandlerNames<M> = HandlerNamesFor<M, 'all'>;

export type HandlersOf<M, Side extends ModuleSide = 'web'> =
  string extends HandlerNamesFor<M, Side>
    ? Readonly<Record<string, Handler>>
    : M extends { contributions: readonly (infer C)[] }
      ? {
          readonly [Name in HandlerNamesFor<
            M,
            Side
          >]: Name extends MigrationNames<M>
            ? MigrationHandler
            : HandlerFor<
                Extract<SideContributionOf<C, Side>, { handler: Name }>
              >;
        }
      : never;

export type WebHandlersOf<M> = HandlersOf<M, 'web'>;
export type ServerHandlersOf<M> = HandlersOf<M, 'server'>;

/** The default export of a module. The host registers every declared contribution itself. */
export interface ExtensionModule<Handlers = Readonly<Record<string, Handler>>> {
  readonly handlers: Handlers;
  /** Runs before any handler. A throw fails activation and removes every registration. */
  activate?(host: Host): void | Promise<void>;
  /** Runs before the host removes registrations. The host removes them even when this throws. */
  deactivate?(host: Host): void | Promise<void>;
  /** Problems for the diagnostics page; an empty list means healthy. */
  diagnose?(host: Host): Promise<{ code: string; messageKey: string }[]>;
}

export function defineExtension<
  const M extends {
    readonly id: string;
    readonly contributions: readonly unknown[];
  } = ExtensionManifest,
  Side extends ModuleSide = 'web',
>(_manifest: M, module: ExtensionModule<HandlersOf<M, Side>>): ExtensionModule {
  return module as unknown as ExtensionModule;
}

/** Registration counts the web host and the test host report. Every count is 0 after disable. */
export type RegistrationCounts = {
  readonly [Kind in ContributionKind]: number;
};

export * from './sandbox';
