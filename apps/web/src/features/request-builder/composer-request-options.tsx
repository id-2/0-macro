/**
 * The Options panel wired into one composer: its trigger, the panel or the
 * chips of active options, and the compile step Send and the preview share.
 * The new-chat and session composers (`ChatComposer`) and the split and phone
 * session composer (`AgentInput`) all mount it the same way.
 */

import { interfaceLanguage } from '@app/lib/i18n';
import type { InputAttachmentData } from '@channel/Input/types';
import { type Accessor, createMemo, createSignal, Show } from 'solid-js';
import { matchRequest } from './core/request-routing';
import {
  RequestOptionChips,
  RequestOptionsPanel,
  RequestOptionsTrigger,
} from './RequestOptionsPanel';
import { compileRequestOptions, hasRequestOptions } from './request-options';
import { createRequestOptionsDraft } from './request-options-draft';

export function createComposerRequestOptions(config: {
  /** Storage key beside the composer's draft; none keeps them in memory. */
  key: Accessor<string | undefined>;
  /** Offer keeping options for the next messages: only in an open session. */
  canKeep: Accessor<boolean>;
  disabled: Accessor<boolean>;
  /** The editor's current export, which Send reads. */
  draft: Accessor<string>;
  attachments: Accessor<InputAttachmentData[]>;
  /** The composer's Think harder choice, the one typed turn option. */
  highEffort?: Accessor<boolean>;
  onAddContext: () => void;
  openAgentSettings: Accessor<(() => void) | undefined>;
  /** Where focus returns when the panel's close button is used. */
  onClose: () => void;
}) {
  const draft = createRequestOptionsDraft(config.key);
  const [open, setOpen] = createSignal(false);

  const matches = createMemo(() => matchRequest(config.draft()));

  /** What Send delivers for a prompt; the preview shows the same result. */
  const compile = (prompt: string, attachments: InputAttachmentData[]) =>
    compileRequestOptions(draft.options(), {
      prompt,
      attachments,
      highEffort: config.highEffort?.() ?? false,
      language: interfaceLanguage() === 'en' ? 'en' : 'ru',
    });

  return {
    open,
    close: () => setOpen(false),
    compile,
    /** One-message options end with the send that used them. */
    sent: () => {
      if (!config.canKeep() || !draft.options().keep) draft.clear();
    },
    /** The panel is open, or chips of active options are showing. */
    visible: () =>
      open() || hasRequestOptions(draft.options()) || draft.options().keep,
    trigger: () => (
      <RequestOptionsTrigger
        open={open()}
        suggested={matches().length > 0}
        active={hasRequestOptions(draft.options())}
        disabled={config.disabled()}
        onToggle={() => setOpen((shown) => !shown)}
      />
    ),
    panel: () => (
      <Show
        when={open()}
        fallback={
          <RequestOptionChips
            options={draft.options()}
            onChange={draft.update}
            disabled={config.disabled()}
          />
        }
      >
        <RequestOptionsPanel
          matches={matches()}
          draft={config.draft()}
          scope={config.key()}
          options={draft.options()}
          onChange={draft.update}
          request={compile(config.draft().trim(), config.attachments())}
          canKeep={config.canKeep()}
          disabled={config.disabled()}
          onClose={() => {
            setOpen(false);
            config.onClose();
          }}
          onAddContext={config.onAddContext}
          onOpenAgentSettings={config.openAgentSettings()}
        />
      </Show>
    ),
  };
}
