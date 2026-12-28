import type { OwnerReason } from './client';
import type { DefaultsDraft } from './defaults-model';
import { type CommandDraft, CommandRunner } from './OwnerAdmin';

/** Checks and applies what an editor holds, after the consequences it names. */
export function DefaultsCommand(props: {
  draft: DefaultsDraft;
  reason: OwnerReason;
  consequences: string;
  onApplied: () => void;
}) {
  const command = (): CommandDraft => ({
    label: 'Проверить изменения',
    supported: props.draft.ok,
    unsupportedReason: props.draft.ok ? undefined : props.draft.error,
    command: {
      command_id: '',
      reason: props.reason,
      action: {
        kind: 'change',
        domain: 'defaults',
        input: props.draft.ok ? props.draft.input : {},
      },
    },
  });
  return (
    <>
      <div class="owner-status" role="status">
        <strong>Что произойдёт</strong>
        <p>{props.consequences}</p>
      </div>
      <CommandRunner draft={command} onApplied={props.onApplied} />
    </>
  );
}
