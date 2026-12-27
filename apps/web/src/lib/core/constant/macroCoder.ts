/**
 * Identity for the first-party "Macro Coding Agent" system bot. Mirrors
 * `bot_id::ROX_CODER_BOT_ID` on the backend. Deliberately a distinct bot
 * from Macro (see `macroAgent.ts`): mentioning Macro answers in chat, while
 * mentioning Macro Coding Agent opens a sandboxed coding-agent session.
 */
export const ROX_CODER_BOT_ID = '00000000-0000-0000-0000-00000000a9e7';

/**
 * Canonical principal id for Macro Coding Agent, matching the `bot|<uuid>` form used
 * for bot senders and participants everywhere else.
 */
export const ROX_CODER_PRINCIPAL_ID = `bot|${ROX_CODER_BOT_ID}`;

/** Display name for the first-party coding agent. */
export const ROX_CODER_NAME = 'Rox Coder';

/** Handle used to find Macro Coding Agent in the mention typeahead (`@coder`). */
export const ROX_CODER_HANDLE = 'coder';

/**
 * Whether an id refers to the Macro Coding Agent bot. Accepts both the bare UUID and
 * the `bot|<uuid>` participant/sender form.
 */
export function isMacroCoderId(id: string | undefined): boolean {
  if (!id) return false;
  const bare = id.startsWith('bot|') ? id.slice('bot|'.length) : id;
  return bare === ROX_CODER_BOT_ID;
}
