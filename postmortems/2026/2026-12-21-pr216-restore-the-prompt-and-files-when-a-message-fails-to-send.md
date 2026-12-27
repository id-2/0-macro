---
pr: 216
title: "fix(agents): restore the prompt and files when a message fails to send"
date: 2026-12-21
area: "agents"
crates:
  - "web"
paths:
  - "apps/web/src/features/agents-view/components/ChatComposer.test.tsx"
  - "apps/web/src/features/agents-view/components/ChatComposer.tsx"
  - "apps/web/src/features/agents-view/views/NewChatPage.tsx"
  - "apps/web/src/features/block-agent/component/AgentComposer.test.tsx"
  - "apps/web/src/features/block-agent/component/AgentComposer.tsx"
  - "apps/web/src/features/block-agent/debug/Gallery.tsx"
  - "apps/web/src/features/block-agent/primitives/session-composer-draft.test.ts"
  - "apps/web/src/features/block-agent/primitives/session-composer-draft.ts"
  - "apps/web/src/features/block-agent/ui/AgentInput.tsx"
  - "postmortems/2026/2026-12-21-pr216-restore-the-prompt-and-files-when-a-message-fails-to-send.md"
severity: user-facing
source: written
---

# fix(agents): restore the prompt and files when a message fails to send

[#216](https://github.com/id-2/0-macro/pull/216).

## Symptom

When an agent message failed to send, the composer was already empty: the
prompt, its attached files, the review notes it carried and a one-shot "Think
harder" choice were gone, with only an error toast left.

## Root cause

The composer clears its draft and editor before handing the prompt off.
`AgentComposer.send` then issued the prompt fire-and-forget and cleared the
attachments at once, and `act` reported a refusal only as a toast, so nothing
on the failure path knew what had been sent. The new-chat page restored the
text only when the box was still empty, dropping it if anything had been typed.

## Fix

`act` now reports whether the prompt was refused, and `send` resolves `false`
for a refused send. A refusal restores the prompt (review notes included) after
any text typed since, and puts its files back once each. A composer that
unmounted before the refusal arrived restores into the session's stored draft
instead of its stale copy. `ChatComposer` re-arms "Think harder" when the send
it carried fails. A stopped agent's no-runtime-access refusal is unchanged: the
transcript explains it and nothing is restored. The new-chat page appends the
failed text the same way.

## How it was found

Code reading of the agent composer send path against the expected behaviour
that a failed send never loses what was written or attached.

## Prevention

`AgentComposer.test.tsx` covers refused and thrown sends with files, text
typed after sending, carried review notes, a no-runtime-access refusal and a
successful send. `ChatComposer.test.tsx` covers "Think harder" coming back.
`session-composer-draft.test.ts` covers restoring after the composer unmounted.

## Prior art

- #55 (`fix(agents): confirm selected model before first prompt`) restored the
  draft when startup rejected a model; it did not cover a send that fails later.
- `adb55cc407b` (`fix(agents): keep both Agents composers on one unsent draft`)
  and `d4b19b0c9f4` (`fix(agents): preserve drafts on Home and New conversation`)
  kept unsent drafts across composers, not drafts lost to a failed send.
