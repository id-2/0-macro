/**
 * The Options panel wired into one composer: its trigger, the panel or the
 * chips of active options, and the compile step Send and the preview share.
 * The new-chat and session composers (`ChatComposer`) and the split and phone
 * session composer (`AgentInput`) all mount it the same way.
 */

import { interfaceLanguage, t } from '@app/lib/i18n';
import type { InputAttachmentData } from '@channel/Input/types';
import { Button } from '@ui';
import { type Accessor, createMemo, createSignal, Show } from 'solid-js';
import { matchRequest } from './core/request-routing';
import { createFeedbackStore } from './feedback-store';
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
  owner: Accessor<string | undefined>;
  onOpen?: () => void;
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
  const feedback = createFeedbackStore(config.owner);
  const [open, setOpen] = createSignal(false);
  const showPanel = () => {
    config.onOpen?.();
    setOpen(true);
  };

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
      const options = draft.options();
      const delivery =
        options.selection &&
        feedback.begin(options.selection, options.format === 'json');
      if (!config.canKeep() || !options.keep) draft.clear();
      if (options.selection) setOpen(false);
      return delivery;
    },
    /** The panel is open, or chips of active options are showing. */
    visible: () =>
      open() ||
      matches().length > 0 ||
      hasRequestOptions(draft.options()) ||
      draft.options().keep,
    trigger: () => (
      <RequestOptionsTrigger
        open={open()}
        suggested={matches().length > 0}
        active={hasRequestOptions(draft.options())}
        disabled={config.disabled()}
        onToggle={() => (open() ? setOpen(false) : showPanel())}
      />
    ),
    panel: () => (
      <Show
        when={open()}
        fallback={
          <>
            <Show when={matches().length || draft.options().selection}>
              <div
                data-composer-controls
                class="flex min-w-0 items-center px-1 pb-1"
              >
                <Button
                  type="button"
                  size="sm"
                  class="min-h-9 max-w-full"
                  variant="secondary"
                  disabled={config.disabled()}
                  aria-expanded={false}
                  onClick={showPanel}
                >
                  <span class="truncate">
                    {draft.options().selection
                      ? t('agentControls.libraryApplied')
                      : t('agentControls.libraryOffer')}
                  </span>
                </Button>
              </div>
            </Show>
            <RequestOptionChips
              options={draft.options()}
              onChange={draft.update}
              disabled={config.disabled()}
            />
          </>
        }
      >
        <RequestOptionsPanel
          feedback={feedback}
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
