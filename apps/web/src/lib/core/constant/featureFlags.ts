import type { FlagKey, ReadKey } from '@app/lib/feature-flags/declared';
import { featureFlagSource } from '@app/lib/feature-flags/source';

/**
 * This constant reflects whether the app is running locally: under the Vite
 * dev server with hot reload (`just run_local`, `bun run dev`), or as the
 * bundle `just stack` builds, which sets `VITE_LOCAL_ONLY` so a headless
 * stack gets the same local-only routes and tools.
 *
 * @returns true in bun run dev and `just stack` bundles, false otherwise
 *
 * Distinct from `import.meta.env.DEV` (true under vite serve *and* local-backend
 * static bundles, including test builds) and `DEV_MODE_ENV` (true whenever
 * MODE=development, including dev.rox.one).
 */
export const LOCAL_ONLY =
  !!import.meta.hot || import.meta.env.VITE_LOCAL_ONLY === 'true';

/**
 * This constant reflects whether the app is running in development mode with dev backend environment
 *
 * @returns true in dev.rox.one and bun run dev, false otherwise
 */
export const DEV_MODE_ENV = import.meta.env.MODE === 'development';

/**
 * What a flag switches when it is not a product capability. A flag with a
 * kind stays off until PostHog (remote) or env or `default` (env-only) turns
 * it on.
 */
export type SwitchKind =
  /** An alternative UI or behaviour. The default one stays in place. */
  | 'variant'
  /** An engine, protocol or provider choice that needs its other side live. */
  | 'transport'
  /** An emergency stop. On means the capability is disabled. */
  | 'stop'
  /** Developer diagnostics. */
  | 'diagnostic'
  /** A product capability held back by the obstacle named above the flag. */
  | 'blocked';

type OnByDefault = { default?: true; kind?: never };
type OffByDefault = { default?: boolean; kind: SwitchKind };

type EnvFlagConfig = { key?: never; env: string } & (
  | OnByDefault
  | OffByDefault
);

type RemoteFlagConfig = {
  /**
   * The PostHog key, declared in the repository's `feature-flags.json` (with
   * a description, its local-stack value and an optional hosted-dev value).
   * Any other string is a type error.
   */
  key: FlagKey;
  /** Omit it for a product capability, which is on by default. */
  kind?: SwitchKind;
};

/** Compile-time / env-only flag. Read with `isFeatureEnabled`. */
export type EnvFlag = {
  enabled: boolean;
};

/**
 * A flag read from the feature-flag source (PostHog, or flagPig on a local
 * stack, where overrides live). Read with `useFeatureFlag`, `ShowFeatureFlag`
 * or `isFeatureEnabled`, which all read the source alone.
 */
export type RemoteFlag = {
  /** The PostHog key this flag reads (`remoteReadKey`). */
  key: ReadKey;
  /**
   * A product capability's `key` as written in the registry. The flag never
   * reads it: PostHog may still hold a partial rollout under it, which
   * answers false to everyone outside it.
   */
  legacyKey?: FlagKey;
  /** Value when the source has no answer for the key. */
  fallback: boolean;
};

export type Flag = EnvFlag | RemoteFlag;

function envOverride(env: string): boolean | undefined {
  const value = import.meta.env[`VITE_${env}`];
  if (value === 'true') return true;
  if (value === 'false') return false;
  return undefined;
}

/** Suffix of the PostHog key a remote product capability reads. */
export const PRODUCT_KEY_SUFFIX = '-v2';

/**
 * The PostHog key a remote flag reads. A product capability (no `kind`)
 * reads `<key>-v2`: no PostHog project defines that key, so it resolves to
 * the fallback and the capability is on for everyone. An operator switches
 * the capability off by creating `<key>-v2` and serving false. A switch
 * reads `key` itself.
 */
export function remoteReadKey(config: {
  key: FlagKey;
  kind?: SwitchKind;
}): ReadKey {
  return config.kind === undefined
    ? `${config.key}${PRODUCT_KEY_SUFFIX}`
    : config.key;
}

/**
 * Where devtools once kept browser-only flag overrides. Overrides now live
 * only in a local stack's flagPig (`feature-flags.json.local`), so a page
 * load deletes what an older build left here.
 */
const RETIRED_OVERRIDES_STORAGE_KEY = 'macro:devtools:flag-overrides';
try {
  globalThis.localStorage?.removeItem(RETIRED_OVERRIDES_STORAGE_KEY);
} catch {
  // No storage (a worker, or a browser that blocks it): nothing to delete.
}

/** One defined flag and what decides it, as devtools lists it. */
export type FlagEntry = {
  /** `key` for a remote flag, `env` for an env-only flag. */
  id: string;
  kind: 'remote' | 'env';
  key?: string;
  /** The key a remote flag reads (`remoteReadKey`). */
  readKey?: string;
  env?: string;
  default: boolean | undefined;
  /** The `VITE_<env>` value of this build. */
  envOverride: boolean | undefined;
};

/** A flag `defineFlag` defined, whose key is a declared one. */
export type DefinedFlag = FlagEntry & { key?: FlagKey; readKey?: ReadKey };

const flagEntries: DefinedFlag[] = [];

/** Every flag `defineFlag` has defined, in definition order. */
export function listFlags(): readonly DefinedFlag[] {
  return flagEntries;
}

/**
 * Define a feature flag. Pass `key` for a remote flag, whose value only the
 * feature-flag source decides, or `env` (and no `key`) for an env-only flag.
 * `env` is the name after `VITE_`, e.g. `'ENABLE_FOO'`; `default` is used when
 * it is unset (omitted: the value of the flag's class, below).
 *
 * A flag without a `kind` is a product capability and is on by default. An
 * env-only one resolves to true. A remote one reads `<key>-v2`
 * (`remoteReadKey`) and is on unless PostHog answers false for that key,
 * which switches it off without a deploy. No PostHog project, an
 * unreachable one, an unknown key and flags still loading all count as no
 * answer, and the flag stays on. The `key` itself is the legacy key: an
 * answer for it changes nothing.
 *
 * A flag with a `kind` is a switch and is off by default. Say what it
 * switches in a comment above it.
 *
 * There are no browser-side overrides of a remote flag: override a switch in
 * a local stack's flagPig (devtools' Flags tab, its dashboard, `just
 * flagpig`), which the web app and the services both read.
 *
 * Remote: `useFeatureFlag(flag)` or `isFeatureEnabled(flag)`.
 * Env-only: `isFeatureEnabled(flag)` only.
 */
export function defineFlag(config: RemoteFlagConfig): RemoteFlag;
export function defineFlag(config: EnvFlagConfig): EnvFlag;
export function defineFlag(config: RemoteFlagConfig | EnvFlagConfig): Flag {
  const onByDefault = config.kind === undefined;

  if (config.key !== undefined) {
    flagEntries.push({
      id: config.key,
      kind: 'remote',
      key: config.key,
      readKey: remoteReadKey(config),
      default: undefined,
      envOverride: undefined,
    });
    return onByDefault
      ? { key: remoteReadKey(config), legacyKey: config.key, fallback: true }
      : { key: remoteReadKey(config), fallback: false };
  }

  // An env-only flag by its env value, then its default, then its class.
  const entry: DefinedFlag = {
    id: config.env,
    kind: 'env',
    env: config.env,
    default: config.default ?? onByDefault,
    envOverride: envOverride(config.env),
  };
  flagEntries.push(entry);
  return { enabled: entry.envOverride ?? entry.default ?? onByDefault };
}

/** Opt into the carousel create menu; otherwise use the detailed launcher. */
export const enableCarouselCreateMenu = defineFlag({
  key: 'enable-carousel-create-menu',
  kind: 'variant',
});

// Translation stays opt-in, including local development, until its rollout is enabled.
export const enableMessageTranslation = defineFlag({
  key: 'enable-message-translation',
  kind: 'variant',
});

/**
 * Imperative snapshot: the source's answer, or the flag's fallback when the
 * source has none (loading, unreachable, unknown key).
 */
export function isFeatureEnabled(flag: Flag): boolean {
  if ('key' in flag) {
    return featureFlagAnswer(flag) ?? flag.fallback;
  }
  return flag.enabled;
}

/**
 * Imperative read that tells "off" from "not answered yet": `undefined` until
 * the source has an answer for the flag.
 */
export function featureFlagAnswer(flag: RemoteFlag): boolean | undefined {
  return featureFlagSource().read(flag.key);
}

/**
 * Shows the SQL behind database answers and tool results in place of the
 * plain-words UI: the SQL toggle and editor, View SQL, the engine's own error
 * text and the server's summary on query tool rows. The default UI never shows
 * SQL. Turn on locally with VITE_SHOW_DATABASE_SQL=true.
 */
export const showDatabaseSql = defineFlag({
  env: 'SHOW_DATABASE_SQL',
  default: false,
  kind: 'variant',
});

/**
 * This constant reflects whether the app is running in production mode with prod backend environment
 *
 * @returns true in rox.one, false otherwise
 */
export const PROD_MODE_ENV = import.meta.env.MODE === 'production';

/**
 * Entity property columns in databases: live read-only columns projecting a
 * property from an entity referenced by another column on the same table.
 * Blocked until production has been checked. The released site is a local-only,
 * development-mode build, so neither mode may turn it on; a developer sets
 * `VITE_ENABLE_ENTITY_PROPERTY_COLUMNS=true`.
 */
export const enableEntityPropertyColumns = defineFlag({
  env: 'ENABLE_ENTITY_PROPERTY_COLUMNS',
  default: false,
  kind: 'blocked',
});

/**
 * The redesigned database editor (`features/database-v2`). Read it through
 * `useDatabaseEditor`, which keeps the old editor hidden while it loads.
 */
export const enableDatabaseV2 = defineFlag({
  key: 'enable-database-v2',
  kind: 'variant',
});

/** Controls appearance editing only; saved icons and colors remain visible. */
export const enableEntityAppearance = defineFlag({
  key: 'enable-entity-appearance',
});

/**
 * Agent teammates: team admins invite an AI agent, with its own account and
 * Rox computer, from Settings → Team → Members.
 */
export const enableAgentTeammates = defineFlag({
  key: 'enable-agent-teammates',
});

/**
 * The teammate sidebar's People pane: who an agent teammate knows, read from
 * its computer through the harness for its owner. The harness checks the
 * same key (`crates/platform/config/feature_flags`) and answers 404 when it is off.
 */
export const enableTeammatePeople = defineFlag({
  key: 'enable-teammate-people',
});

/**
 * Auto in the agent composer's mode switch: the agent harness picks Chat or
 * Code per prompt. The backend checks the same key.
 */
export const enableComposerAutoMode = defineFlag({
  key: 'enable-composer-auto-mode',
});

/**
 * Lets people choose the agent and model new conversations start on, in Agent
 * settings and from the model selector's card. Off, saved defaults are ignored.
 */
export const enableConversationDefaults = defineFlag({
  key: 'enable-conversation-defaults',
});

/** Shows the Reviews shortcut in Tasks; copied Reviews links remain accessible. */
export const enableTasksReviews = defineFlag({
  key: 'enable-tasks-reviews',
});

/**
 * Sends a new session's first prompt on its create. A harness that predates
 * `promptActionId` and `promptAttachments` ignores them, duplicating the
 * prompt bubble and dropping its files, so deployed environments stay off
 * until that harness is live; local stacks build both together.
 */
export const enableFirstPromptOnCreate = defineFlag({
  key: 'enable-first-prompt-on-create',
  kind: 'transport',
});

/**
 * Per-agent permissions over the SDK methods an agent's programs call:
 * Settings → Agents → Permissions and the chat cards (approvals, blocked
 * programs, ShowPermissions, ChangePermissions proposals). The harness and
 * DSS read the same key per person.
 */
export const enableAgentPermissions = defineFlag({
  key: 'enable-agent-permissions',
  kind: 'transport',
});

/** Gantt charts. */
export const enableGantt = defineFlag({
  key: 'enable-gantt',
});

/** Tree layout in Tasks: each subtask nests under its parent task. */
export const enableTaskTree = defineFlag({
  key: 'enable-task-tree',
});

/**
 * Tasks list and tree: choose, resize and reorder the property columns.
 * Blocked: upstream still has it off outside local stacks, and it has not been
 * checked against Rox's own Tasks layouts.
 */
export const enableTaskColumns = defineFlag({
  key: 'enable-task-columns',
  kind: 'blocked',
});

/**
 * Redesigned Drive workspace (unified My Drive hierarchy, List/Grid/Columns
 * views, inline rename and folder creation, Shared with me provenance, Trash,
 * and undoable moves/deletes).
 */
export const enableDriveRedesign = defineFlag({
  key: 'enable-drive-redesign',
});

/**
 * Unified project containers in Drive and Projects: projects appear in Drive,
 * can nest inside folders, contain documents and subfolders in a Files tab,
 * and support per-item parent-access inheritance restrictions in the Share
 * modal.
 */
export const enableProjectFolders = defineFlag({
  key: 'enable-project-folders',
});

export const ENABLE_PDF_MODIFICATION_DATA_AUTOSAVE = defineFlag({
  env: 'ENABLE_PDF_MODIFICATION_DATA_AUTOSAVE',
  default: true,
}).enabled;

export const ENABLE_PDF_LOCATION_AUTOSAVE = defineFlag({
  env: 'ENABLE_PDF_LOCATION_AUTOSAVE',
  default: true,
}).enabled;

export const ENABLE_PDF_TABS = defineFlag({
  env: 'ENABLE_PDF_TABS',
  default: true,
}).enabled;

export const ENABLE_PDF_MARKUP = defineFlag({
  env: 'ENABLE_PDF_MARKUP',
  default: true,
}).enabled;

// Runs the JavaScript embedded in a PDF. Blocked:
// NOTE: disabling scripting: event listener needs to be properly unmounted first
// this is the offending line in our pdfjs repo, which has been fixed in the upstream
// https://github.com/macro-inc/pdf.js/blob/d22768d78ebaaf038707d3d926992a7aeb88e730/web/pdf_scripting_manager.js?plain=1#L59
export const ENABLE_SCRIPTING = defineFlag({
  env: 'ENABLE_SCRIPTING',
  default: false,
  kind: 'blocked',
}).enabled;

// Historical key retained at the deployed PostHog boundary. This selects the
// dedicated DSS sync socket; deploy DSS before enabling.
export const syncViaGateway = defineFlag({
  key: 'sync-via-gateway',
  kind: 'transport',
});

export const ENABLE_PDF_MULTISPLIT = defineFlag({
  env: 'ENABLE_PDF_MULTISPLIT',
  default: true,
}).enabled;

export const ENABLE_PROJECT_SHARING = defineFlag({
  env: 'ENABLE_PROJECT_SHARING',
  default: true,
}).enabled;

export const ENABLE_LIVE_INDICATORS = defineFlag({
  env: 'ENABLE_LIVE_INDICATORS',
  default: true,
}).enabled;

export const ENABLE_PROFILE_PICTURES = defineFlag({
  env: 'ENABLE_PROFILE_PICTURES',
  default: true,
}).enabled;

export const ENABLE_VIDEO_BLOCK = defineFlag({
  env: 'ENABLE_VIDEO_BLOCK',
  default: true,
}).enabled;

export const ENABLE_DOCX_TO_PDF = defineFlag({
  env: 'ENABLE_DOCX_TO_PDF',
  default: true,
}).enabled;

/**
 * Open DOCX files in the collaborative DOCX editor instead of the converted
 * PDF.
 */
export const enableDocxEditor = defineFlag({
  key: 'enable-docx-editor',
});

export const ENABLE_MARKDOWN_LIVE_COLLABORATION = defineFlag({
  env: 'ENABLE_MARKDOWN_LIVE_COLLABORATION',
  default: true,
}).enabled;

export const ENABLE_EMAIL = defineFlag({
  env: 'ENABLE_EMAIL',
  default: true,
}).enabled;

export const ENABLE_BLOCK_IN_BLOCK = defineFlag({
  env: 'ENABLE_BLOCK_IN_BLOCK',
  default: true,
}).enabled;

export const ENABLE_SEARCH_SERVICE = defineFlag({
  env: 'ENABLE_SEARCH_SERVICE',
  default: true,
}).enabled;

export const ENABLE_MARKDOWN_DIFF = defineFlag({
  env: 'ENABLE_MARKDOWN_DIFF',
  default: true,
}).enabled;

// Sends service requests and sockets with a bearer token instead of the
// session cookie.
export const ENABLE_BEARER_TOKEN_AUTH = defineFlag({
  env: 'ENABLE_BEARER_TOKEN_AUTH',
  default: false,
  kind: 'transport',
}).enabled;

// Copies each top-level block's text into the state synced to collaborators.
// Saves already carry that text; this changes the live sync format, so every
// client of a document must agree on it. Off in development builds too.
export const ENABLE_MARKDOWN_SEARCH_TEXT = defineFlag({
  env: 'ENABLE_MARKDOWN_SEARCH_TEXT',
  default: false,
  kind: 'transport',
}).enabled;

// Adds synced blocks and whiteboard sections, arrows, images and nested
// boards to documents. Every build reads them. A tab still running a build
// from before them deletes them, and edits made beside them, when it next
// saves. Turn on once no such tab is open and no rollback to such a build is
// planned: docs/runbooks/release-compatibility.md. Off in development too.
export const ENABLE_NEW_DOCUMENT_BLOCKS = defineFlag({
  env: 'ENABLE_NEW_DOCUMENT_BLOCKS',
  default: false,
  kind: 'transport',
}).enabled;

// TODO - comments are not stable in markdown multiplayer, they will need more work.
export const ENABLE_MARKDOWN_COMMENTS = defineFlag({
  env: 'ENABLE_MARKDOWN_COMMENTS',
  default: true,
}).enabled;

export const ENABLE_MENTION_TRACKING = defineFlag({
  env: 'ENABLE_MENTION_TRACKING',
  default: true,
}).enabled;

export const ENABLE_CHAT_CHANNEL_ATTACHMENT = defineFlag({
  env: 'ENABLE_CHAT_CHANNEL_ATTACHMENT',
  default: true,
}).enabled;

export const ENABLE_SVG_PREVIEW = defineFlag({
  env: 'ENABLE_SVG_PREVIEW',
  default: true,
}).enabled;

// Shows time to first token under assistant messages.
export const ENABLE_TTFT = defineFlag({
  env: 'ENABLE_TTFT',
  default: DEV_MODE_ENV,
  kind: 'diagnostic',
}).enabled;

// The Force sync button on each inbox in Settings → Email.
export const ENABLE_INBOX_RESYNC = defineFlag({
  env: 'ENABLE_INBOX_RESYNC',
  default: true,
}).enabled;

export const ENABLE_INBOX_SYNC_STATUS = defineFlag({
  env: 'ENABLE_INBOX_SYNC_STATUS',
  default: true,
}).enabled;

export const ENABLE_EMAIL_SHARING = defineFlag({
  env: 'ENABLE_EMAIL_SHARING',
  default: true,
}).enabled;

// Notifications for a document mentioned in a message. Off marks each one
// done as it arrives.
export const ENABLE_DOCUMENT_MENTION_NOTIFICATIONS = defineFlag({
  env: 'ENABLE_DOCUMENT_MENTION_NOTIFICATIONS',
  default: true,
}).enabled;

// Document cards in read-only markdown. A form always renders its card.
export const ENABLE_STATIC_DOCUMENT_CARDS = defineFlag({
  env: 'ENABLE_STATIC_DOCUMENT_CARDS',
  default: true,
}).enabled;

// AI writing in the markdown editor. Blocked: the generate callback in
// MarkdownEditor.tsx is a stub until generation moves to the connection
// gateway, so the menu would spin without writing.
export const ENABLE_MARKDOWN_AI_GENERATE = defineFlag({
  env: 'ENABLE_MARKDOWN_AI_GENERATE',
  default: false,
  kind: 'blocked',
}).enabled;

export const ENABLE_UNIFIED_LIST_AI_INPUT = defineFlag({
  env: 'ENABLE_UNIFIED_LIST_AI_INPUT',
  default: true,
}).enabled;

export const ENABLE_EMAIL_SCHEDULED_SEND = defineFlag({
  env: 'ENABLE_EMAIL_SCHEDULED_SEND',
  default: true,
}).enabled;

export const ENABLE_FEATURED_SEARCH_RESULTS = defineFlag({
  env: 'ENABLE_FEATURED_SEARCH_RESULTS',
  default: true,
}).enabled;

export const ENABLE_PROXY_EMAIL_IMAGES = defineFlag({
  env: 'ENABLE_PROXY_EMAIL_IMAGES',
  default: true,
}).enabled;

// Hides non-signal mail from inbox lists and unread counts. The default
// lists all mail, and the Focus tab is the signal view.
export const ENABLE_CLIENT_EMAIL_SIGNAL_FILTER = defineFlag({
  env: 'ENABLE_CLIENT_EMAIL_SIGNAL_FILTER',
  default: false,
  kind: 'variant',
}).enabled;

export const ENABLE_APP_STORE_QR_CODE = defineFlag({
  env: 'ENABLE_APP_STORE_QR_CODE',
  default: true,
}).enabled;

// Rox comments on a pull request. Blocked: prDiscussionSource.ts keeps the
// threads in memory, so a reload loses every comment.
export const ENABLE_PR_DISCUSSION_INPUT = defineFlag({
  env: 'ENABLE_PR_DISCUSSION_INPUT',
  default: false,
  kind: 'blocked',
}).enabled;

export const USE_MACRO_PR_SUMMARY_BLOCK = defineFlag({
  env: 'USE_MACRO_PR_SUMMARY_BLOCK',
  default: true,
}).enabled;

export const ENABLE_CALLKIT = defineFlag({
  env: 'ENABLE_CALLKIT',
  default: true,
}).enabled;

export const ENABLE_MARKDOWN_SIDE_PANEL = defineFlag({
  env: 'ENABLE_MARKDOWN_SIDE_PANEL',
  default: true,
}).enabled;

// One floating composer for messages, thread replies and edits on desktop.
// The default keeps inline thread and edit inputs. Touch always uses the
// floating one.
export const UNIFIED_CHANNEL_INPUT = defineFlag({
  env: 'UNIFIED_CHANNEL_INPUT',
  default: false,
  kind: 'variant',
}).enabled;

export const ENABLE_GRAPHQL_BACKFILL = defineFlag({
  env: 'ENABLE_GRAPHQL_BACKFILL',
  default: true,
}).enabled;

export const ENABLE_CALLS = true;

// Emergency stop for CRM contact results in @ mentions and Command K/mobile
// name searches. Companies and Rox users remain searchable.
export const disableCrmContactSearch = defineFlag({
  key: 'disable-crm-contact-search',
  kind: 'stop',
});

// Stores each contact's `GraphqlContact.lists` in the local cache.
export const enableContactLists = defineFlag({
  key: 'enable-contact-lists',
});

// In a tab without the local cache, reads the people typed text names from the
// whole directory (`GraphqlUser.contactsNamedBy`) instead of the exact-name
// scan of the first 2,000 contacts.
export const enableNamedContactSearch = defineFlag({
  key: 'enable-named-contact-search',
});

// No dev override: the server requires this same remote flag before accepting writes.
export const enableCrmMemberAccessChanges = defineFlag({
  key: 'enable-crm-member-access-changes',
});

// Excluding an email thread from CRM, and the Excluded threads settings.
// No local override: the server independently requires this flag. Every
// ingestion and Team email reader binary of a deployment must support
// exclusions first: an older one still shows an excluded thread.
export const enableCrmThreadExclusions = defineFlag({
  key: 'enable-crm-thread-exclusions',
});

// Selective email contribution in CRM; authoring requires the matching server gate.
export const enableCrmSelectiveEmailContribution = defineFlag({
  key: 'enable-crm-selective-email-contribution',
});

// Opting in secondary and shared inboxes. Blocked: the server keeps its gate
// (`multi_inbox_available`) off, so turning this on alone offers a choice the
// server refuses.
export const enableCrmMultiInbox = defineFlag({
  key: 'enable-crm-multi-inbox',
  kind: 'blocked',
});

// Private records in CRM: a member makes CRM companies and people they added
// private, or Team again. The server also checks authoring during rollout.
export const enableCrmPrivateRecords = defineFlag({
  key: 'enable-crm-private-records',
});

// Delete for CRM companies and people on their pages, in row menus and for a
// selection, and an agent's deletion review card. Blocked: an internal rollout
// only, and the agent harness keeps the same flag off.
export const enableCrmRecordDeletion = defineFlag({
  key: 'enable-crm-record-deletion',
  kind: 'blocked',
});

// CRM record merging; the server requires this same remote flag before merging.
export const enableCrmMerge = defineFlag({
  key: 'enable-crm-merge',
});

// Phone numbers on CRM records.
export const enableCrmPhoneNumbers = defineFlag({
  key: 'enable-crm-phone-numbers',
});

// Company collections (lists). Off keeps the stored lists.
export const enableCrmLists = defineFlag({
  key: 'enable-crm-lists',
});

/** Prefill the editable Source property from contextual task actions. */
export const enableTaskSourceProperty = defineFlag({
  key: 'enable-task-source-property',
});

/**
 * Start Date on tasks and projects: the Start and Due pills and their own
 * pickers, the details row, the composers, and the range in list cells and
 * board cards.
 */
export const enableTaskStartDate = defineFlag({
  key: 'enable-task-start-date',
});

/**
 * Time tracking on tasks: the Time pill and its entries, the running timer,
 * and Time logged wherever task properties show. The backend refuses time
 * writes under the same key.
 */
export const enableTimeTracking = defineFlag({
  key: 'enable-time-tracking',
});

/**
 * Google Drive's reviewed import (`ImportFromGoogleDrive`): its Drive row in
 * the files import dialog runs the Drive importer instead of the agent-led
 * import.
 */
export const enableGoogleDriveImport = defineFlag({
  key: 'enable-google-drive-import',
});

/**
 * The Attio CRM import: its row in the CRM import dialog and its import
 * action.
 */
export const enableAttioImport = defineFlag({
  key: 'enable-attio-import',
});

/** Task-composer template selection, authoring, and saved-draft recovery. */
export const enableTaskTemplates = defineFlag({
  key: 'enable-task-templates',
});

export const enableProjectTemplates = defineFlag({
  key: 'enable-project-templates',
});

// Mail's search field takes over the list header while searching, lists
// recent searches, and keeps the rows on screen while results load; on phones
// it adds a search page to the Email list.
export const enableEmailWideSearch = defineFlag({
  key: 'enable-email-wide-search',
});

// The Focus tab in Mail: signal threads the email focus worker classified as
// worth the owner's attention. The worker reads this same flag for each inbox
// owner and classifies only theirs, so a rollout step changes both together.
// Blocked: the flag is the worker's only check before it sends an owner's
// mail to the classifier model and records the spend on that owner. Until the
// worker asks for the owner's consent or an AI admission, it classifies only
// for owners PostHog answers true for, and the tab stays empty for the rest.
export const enableEmailFocus = defineFlag({
  key: 'enable-email-focus',
  kind: 'blocked',
});

// Draft reply in Mail: a thread's reply row writes an AI reply to its latest
// message as a saved draft, and Settings → Email can have Focus threads
// drafted ahead of time. The email service reads the same flag per person.
export const enableEmailDraftReply = defineFlag({
  key: 'enable-email-draft-reply',
});

// Label management in Mail: create, rename and delete an inbox's labels and
// apply them to an email. Blocked: it writes to the person's Gmail or Outlook
// account, so it stays off, hosted dev included, until a real provider round
// trip passes. The email service reads the same flag before a Gmail rename.
export const enableEmailLabelManagement = defineFlag({
  key: 'enable-email-label-management',
  kind: 'blocked',
});

export const enableHistoryComponent = defineFlag({
  key: 'enable-history-component',
});

// Outlook beside Google on onboarding's work step. The app also asks the
// server whether this user may connect Outlook (`enable-outlook` and
// `OUTLOOK_CONNECTIONS_ENABLED`) and hides the choice when it may not.
export const enableMicrosoftSignup = defineFlag({
  key: 'enable-microsoft-signup',
});

// Persist soup filters, predicates and tabs across reloads (on by default;
// users can toggle it in Appearance -> Interface).
export const enableSoupFilterPersistence = defineFlag({
  key: 'enable-soup-filter-persistence',
});

/**
 * Typed search in the Search view: operators in its field with their
 * suggestions and tips, and the phone's operator pills. Off, the Search view
 * filters from its filter row and phone Search by its category pills.
 */
export const enableSearchOperators = defineFlag({
  key: 'enable-search-operators',
});

export const enableInboxNotifiedSort = defineFlag({
  key: 'enable-inbox-notified-sort',
});

/** Serves calendar reads from the normalized cache. */
export const enableGraphqlCalendar = defineFlag({
  key: 'enable-graphql-calendar',
  kind: 'transport',
});

/**
 * Fills the cache through one streamed response per pass instead of the paged
 * backfill. Off, or on a host that cannot stream (an
 * older native build), the paged backfill runs as before.
 */
export const enableStreamedCacheSync = defineFlag({
  key: 'enable-streamed-cache-sync',
});

/** Independent emergency stop for the browser cache. */
export const disableBrowserTursoCache = defineFlag({
  key: 'disable-browser-turso-cache',
  kind: 'stop',
});

// Invert at the call site: on hides the auto-update UI.
// Emergency stop for the update prompt.
export const disableAutoUpdateUi = defineFlag({
  key: 'disable-auto-update-ui',
  kind: 'stop',
});

// Calendar event search UI: the Search view's Calendar type (and calendar
// rows) plus the in-calendar keyword search. Blocked: the search service
// drops calendar events from every search until `CALENDAR_SEARCH_ENABLED` is
// set, which needs the deployment's calendar index created and backfilled.
export const enableCalendarSearchUi = defineFlag({
  key: 'enable-calendar-search-ui',
  kind: 'blocked',
});

export function isCalendarSearchUiEnabled(): boolean {
  return isFeatureEnabled(enableCalendarSearchUi);
}

// Team out of office: the calendar side panel's "Team out of office" section
// and the read-only teammate absence chips on the grid. Purely additive: when
// off, the section never mounts and no team out-of-office query is issued.

export const enableCalendarTeamOoo = defineFlag({
  key: 'enable-calendar-team-ooo',
});

// Tasks on the calendar: the side panel's Tasks section (my open tasks, soonest
// due first) and a flag on each task's due day in the all-day row, month and
// agenda. Purely additive: when off, the section never mounts and no task
// query is issued. Read together with enable-task-start-date.
export const enableCalendarTasks = defineFlag({
  key: 'enable-calendar-tasks',
});

// Read-only team calendar projections; the server separately controls rollout.
export const enableCalendarTeamSharing = defineFlag({
  key: 'enable-calendar-team-sharing',
});

// A guest adding guests: the event details "Add guests" action and the
// composer's add-only guest editing. The invite endpoints enforce the
// organizer's policy unflagged, so this only hides the entry points.

export const enableCalendarGuestInvites = defineFlag({
  key: 'enable-calendar-guest-invites',
});

// Forwarding an invitation: event details' and the editor's "Forward
// invitation", offered where a guest cannot add guests, which emails the
// event's .ics from the inbox holding the viewer's copy. No send through a
// real mail provider has been checked yet.
export const enableCalendarInvitationForward = defineFlag({
  key: 'enable-calendar-invitation-forward',
});

// Adding a channel-shared event to your own calendar: the "Add to calendar"
// action on a shared event's mention card. "Download .ics" beside it is not
// gated. No import into a real Google calendar has been checked yet. The agent's
// AddSharedCalendarEvent tool reads the server switch
// ENABLE_CALENDAR_ADD_SHARED_EVENT instead.
export const enableCalendarAddSharedEvent = defineFlag({
  key: 'enable-calendar-add-shared-event',
});

// A person's default time zone: the Time zone row in Settings › Calendar,
// the prompt when the device's zone differs, filling an unknown zone from the
// device once, and new events, routines and reminders defaulting to it. Off
// keeps every zone on the device's, as before; the server reads a stored zone
// either way, and nothing stores one while this is off.
export const enableCalendarTimeZoneSetting = defineFlag({
  key: 'enable-calendar-time-zone-setting',
});

// Sharing a personal tag with the team: the "Share with team" action on
// personal tags in Settings › Tags, and the prompt that merges into an
// existing team label when the names collide. The backend endpoints ship
// ungated, so flipping this off only hides the entry point.
export const enableTagTeamSharing = defineFlag({
  key: 'enable-tag-team-sharing',
});

// Redesigned desktop Chat sections and phone section tabs.
export const enableChatSidebarSections = defineFlag({
  key: 'enable-chat-sidebar-sections',
});

// Channel and Chat section Notification Settings (All messages, Messages
// involving me, Nothing, Custom) beside Mute, in place of Only @mentions.
export const enableChannelNotificationSettings = defineFlag({
  key: 'enable-channel-notification-settings',
});

// Notification settings for one agent session (Everything, Only when it
// needs me, Custom, Nothing) in its row, title and phone menus.

export const enableAgentSessionNotificationSettings = defineFlag({
  key: 'enable-agent-session-notification-settings',
});

// Opt-in vertical resizing for desktop Chat sections. Keep it off in development
// too so sections use their natural height unless its flag source (PostHog or flagPig) enables it.
export const enableChatSidebarSectionResize = defineFlag({
  key: 'enable-chat-sidebar-section-resize',
  kind: 'variant',
});

// Desktop channel gutter: a bell toggle opening a list of what was unread when
// the channel opened, each entry held until it is marked done.
export const enableChannelNotificationGutter = defineFlag({
  key: 'enable-channel-notification-gutter',
});

// Manual and smart channel labels, including their queries and drag/drop UI.

export const enableChannelTags = defineFlag({
  key: 'enable-channel-tags',
});

// The Threads tab of the original Chat sidebar: channel threads filtered by
// conversation. The sidebar has tabs only while enableChatSidebarSections is
// off, so with sections on this tab cannot be reached.
export const enableChannelThreadsPreview = defineFlag({
  key: 'enable-channel-threads-preview',
  kind: 'variant',
});

// The "Activity" section in the entity side panel: the entity's recent
// activity timeline from the GraphQL activity log (who did what, when).
// Purely additive — when off, the section never mounts and no activity
// query is issued.
export const enableEntityActivitySection = defineFlag({
  key: 'enable-entity-activity-section',
});

// The Activity view: the user's own activity feed from the GraphQL activity
// log, replacing the retired soup/notification-derived timeline. Gates the
// view (the /activity route redirects to the inbox when off) and its
// sidebar entry.
export const enableActivityFeed = defineFlag({
  key: 'enable-activity-feed',
});

/**
 * Notifications a person, agent or script writes with
 * `rox.notifications.send`: their "Agent pings" setting. The notification
 * service refuses to send while the same flag is off for the sender.
 */
export const enableAgentNotifications = defineFlag({
  key: 'enable-agent-notifications',
});

// Unread numbers in the navigation. Blocked: they stay off in every
// environment while unread counts are being investigated. Unread dots
// continue to use the subscription.
export const enableNavigationUnreadCounts = defineFlag({
  env: 'ENABLE_NAVIGATION_UNREAD_COUNTS',
  default: false,
  kind: 'blocked',
});

// Agents home: pending updates from coding agents shown as a stack under the
// new-chat composer, and the Open PRs section in the Agents sidebar.
export const enableAgentUpdates = defineFlag({
  key: 'enable-agent-updates',
});

/** Enables Universal Input in Command K and mobile Search. */
export const enableUniversalInput = defineFlag({
  key: 'enable-universal-input',
});

// Private conversations with agent personas. Each conversation's agent
// context also shows as a session in Agents and Home until the harness sets
// `HIDE_AGENT_DM_SESSIONS`. Override with VITE_ENABLE_AGENT_DMS.
export const ENABLE_AGENT_DMS = defineFlag({
  env: 'ENABLE_AGENT_DMS',
  default: true,
}).enabled;

// The built-in @cursor mention, using the mentioning user's own Cursor account.
// Account setup is checked after the mention; this flag controls discovery.
export const enableCursorAgents = defineFlag({
  key: 'enable-cursor-agents',
});

// Custom task statuses: Settings > Tasks edits the personal and team status
// catalogs. Blocked until the status catalog switch has run.
export const enableCustomTaskStatuses = defineFlag({
  key: 'enable-custom-task-statuses',
  kind: 'blocked',
});

// Codex composer choices.
export const enableCodexAgents = defineFlag({
  key: 'enable-codex-agents',
});

// Rox's built-in routine templates (Sort my inbox, Morning brief, ...): the
// desktop preview, Discover library, and New routine's Templates section.
// Shared templates follow enableRoutineSharing.
export const enableRoutineStarterTemplates = defineFlag({
  key: 'enable-routine-starter-templates',
});

// The board is a view of an existing routine. Turn it off independently
// when the scheduled-action service has not yet received the Flow routes.
export const enableRoutineFlow = defineFlag({
  key: 'enable-routine-flow',
  env: 'ENABLE_ROUTINE_FLOW',
});

// Routines AI picks for the user from the catalog: sidebar cards, the
// Routines page and onboarding's last step. Blocked: the server keeps
// `enable-routine-suggestions` blocked because `suggestion_generation` opens
// `SessionBilling::NonBillable`, where `AiAdmissionService` returns `Ok(())`
// without consent; web stays off by default in symmetry with the server.
export const enableRoutineSuggestions = defineFlag({
  key: 'enable-routine-suggestions',
  kind: 'blocked',
});

// New routine drafts in the background: the dialog shows the draft's progress,
// it keeps going after the dialog closes, and a toast says when it is ready.
// Off, the dialog waits on the blocking draft request as before. The
// background routes must be deployed before this turns on.
export const enableRoutineBackgroundDrafts = defineFlag({
  key: 'enable-routine-background-drafts',
});

// Suggestions: the For you feed of proactive suggestions. Blocked: the server
// keeps `enable-suggestions` blocked because `suggestion_generation` opens
// `SessionBilling::NonBillable`, where `AiAdmissionService` returns `Ok(())`
// without consent; web stays off by default in symmetry with the server.
export const enableSuggestions = defineFlag({
  key: 'enable-suggestions',
  kind: 'blocked',
});

// Event triggers (Rox and GitHub events). The server checks the same key per
// routine owner, on save and before each run.
export const enableEventRoutines = defineFlag({
  key: 'enable-event-routines',
});

// The "Email labeled" routine trigger. The server checks the same key per
// routine owner, on save and before each run.
export const enableEmailLabeledTrigger = defineFlag({
  key: 'enable-email-labeled-trigger',
});

// The "Task is due" and "Task starts" routine triggers. The server checks the
// same key per routine owner, on save and before each run.
export const enableTaskDateTriggers = defineFlag({
  key: 'enable-task-date-triggers',
});

// The Recent view: the touched-by-me feed (everything the viewer mutated,
// newest own-touch first). Gates the view (the route redirects to the inbox
// when off) and its sidebar entry.
export const enableRecentView = defineFlag({
  key: 'enable-recent-view',
});

/**
 * The in-browser PowerPoint editor (`block-pptx`). Off shows uploaded
 * `.pptx` files as before: download only.
 */
export const enablePptxEditor = defineFlag({
  key: 'enable-pptx-editor',
});

/**
 * New PowerPoint presentations from the create menus (Launcher, a project's
 * New menu, and the mobile create sheet). Needs the editor too. Off by
 * default everywhere, dev included, until the blank-deck flow is ready to
 * show.
 */
export const enablePptxCreate = defineFlag({
  key: 'enable-pptx-create',
});

/**
 * The in-browser Photoshop editor (`block-psd`). Off shows uploaded `.psd`
 * and `.psb` files for download only, and hides creating them.
 */
export const enablePsdEditor = defineFlag({
  key: 'enable-psd-editor',
});

/**
 * The in-browser Figma file viewer (`block-fig`). Off shows uploaded `.fig`
 * files as before: download only.
 */
export const enableFigViewer = defineFlag({
  key: 'enable-fig-viewer',
});

/**
 * Artifacts (`block-artifact`): HTML pages agents publish as Rox items,
 * shown in Rox's frame. Off shows an artifact as unavailable. Blocked: the
 * backend reads the same key before creating or saving one and keeps it off.
 */
export const enableArtifacts = defineFlag({
  key: 'enable-artifacts',
  kind: 'blocked',
});

/**
 * The in-browser Illustrator editor (`block-ai`) and creating `.ai`
 * documents. Off shows uploaded `.ai` files as before: download only.
 */
export const enableAiEditor = defineFlag({
  key: 'enable-ai-editor',
});

/**
 * Slides (`block-canvas`): New deck in the create menus, a canvas's Slides
 * view, and importing Claude decks. Off keeps a canvas on its board, as
 * before, and refuses deck imports; Claude design canvases still import.
 */
export const enableSlides = defineFlag({
  key: 'enable-slides',
});

/**
 * Automatic in-app feature tours on desktop views (`features/tours`).
 * VITE_ENABLE_IN_APP_TOURS=true on a localhost dev build does not decide this
 * flag: it reopens every tour from its first step on each mount while working
 * on one.
 */
export const enableInAppTours = defineFlag({
  key: 'enable-in-app-tours',
});

/**
 * Personal WhatsApp linked devices: the External tab, pairing, adding chats
 * to Rox and sharing them by mention in channels. The only rollout gate;
 * the backend always serves the routes.
 */
export const enableWhatsappLinked = defineFlag({
  key: 'enable-whatsapp-linked',
});

/**
 * Asks iOS app users for an App Store rating after a successful action
 * (`lib/core/mobile/appReview.ts`).
 */
export const enableIosAppReviewPrompt = defineFlag({
  key: 'enable-ios-app-review-prompt',
});

/**
 * Passwords v1: the `/passwords` route and its rail and dock entries (which
 * also need a team). The backend evaluates the same key.
 */
export const enablePasswords = defineFlag({
  key: 'enable-passwords-v1',
});

/**
 * The reviewed Asana import (`ImportFromAsana`). The backend gates the same
 * key (`ImportSource::rollout_flag`). While it is off the Tasks import card
 * keeps handing Asana to the agent.
 */
export const enableAsanaImport = defineFlag({
  key: 'enable-asana-import',
});

/**
 * The ClickUp import: its row in the tasks import dialog. The backend refuses
 * ImportFromClickup with the same key off.
 */
export const enableClickupImport = defineFlag({
  key: 'enable-clickup-import',
});

/**
 * A task or project date without a time, held at 00:00 UTC, is that calendar
 * day for every viewer: the app reads it as that day, writes whole days that
 * way, and sends its time zone so lists compare them by the viewer's day. Off
 * keeps today's instants.
 */
export const enableWholeDayDates = defineFlag({
  key: 'enable-whole-day-dates',
});

/** Developer tools for Rox staff: their panel and its command. */
export const enableDevtools = defineFlag({
  key: 'enable-devtools',
  kind: 'diagnostic',
});

/**
 * Extension surfaces v2: what enabled extensions declare as `styleSlot`,
 * `sidebarGroup`, `slot`, `contentTransform`, `composerSource`, and `theme`
 * reaches the screen, and the sidebar rail holds a fixed zone of at most four
 * extension panels with its own overflow menu. When off, those contributions
 * still register but change nothing on screen. Document providers are not
 * behind this flag.
 */
export const enableExtensionSurfacesV2 = defineFlag({
  key: 'enable-extension-surfaces-v2',
});

// ---------------------------------------------------------------------------
// Rox UI Overhaul (2026-12) feature flags
// ---------------------------------------------------------------------------

/** 28 authentic Rox theme collections (56 Light & Dark variants). */
export const enableRoxOverhaulThemes = defineFlag({
  env: 'ENABLE_ROX_OVERHAUL_THEMES',
  default: true,
});

/** Left/Top navigation placement, 5 density presets (A-E), reorder, and Rune Icons option. */
export const enableRoxOverhaulNav = defineFlag({
  env: 'ENABLE_ROX_OVERHAUL_NAV',
  default: true,
});

/** Home Bento v4: status strip, Ask Rox 2/3 + Top 7 sessions 1/3, shortcuts, videos, recent items, drag/resize, activity panel. */
export const enableRoxOverhaulHomeBento = defineFlag({
  env: 'ENABLE_ROX_OVERHAUL_HOME_BENTO',
  default: true,
});

/** Quick actions bar at the top of the sections in `SECTION_QUICK_ORDER`. */
export const enableRoxOverhaulSectionQuickBar = defineFlag({
  env: 'ENABLE_ROX_OVERHAUL_SECTION_QUICK_BAR',
  default: true,
});

/** Calendar overhaul: mini-month week highlight, mode tabs, live current-time line. */
export const enableRoxOverhaulCalendar = defineFlag({
  env: 'ENABLE_ROX_OVERHAUL_CALENDAR',
  default: true,
});

/** Drive & Bases overhaul: quick actions, pinned folders, custom tags, templates. */
export const enableRoxOverhaulDrive = defineFlag({
  env: 'ENABLE_ROX_OVERHAUL_DRIVE',
  default: true,
});

/** Calls & Meetings overhaul: 6 quick tiles, featured upcoming card, AI summary list. */
export const enableRoxOverhaulCalls = defineFlag({
  env: 'ENABLE_ROX_OVERHAUL_CALLS',
  default: true,
});

/** Chats overhaul: pinned contacts row and customizable per-channel tabs. */
export const enableRoxOverhaulChatTabs = defineFlag({
  env: 'ENABLE_ROX_OVERHAUL_CHAT_TABS',
  default: true,
});

/** Integrated Rox Feed: curated + community, RSS/Cards views, voting, privacy-scoped comments, 4-group categories. */
export const enableRoxOverhaulFeed = defineFlag({
  env: 'ENABLE_ROX_OVERHAUL_FEED',
  default: true,
});

/** Settings Variant C: flat 8-hub navigation with internal tabs and backward-compatible URL redirects. */
export const enableRoxSettingsVariantC = defineFlag({
  env: 'ENABLE_ROX_SETTINGS_VARIANT_C',
  default: true,
});
