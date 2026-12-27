import { t } from '@app/lib/i18n';
import { Button } from '@ui';
import { For, Match, type ParentProps, Show, Switch } from 'solid-js';
import { match } from 'ts-pattern';
import {
  type BotEdit,
  type BotProposal,
  currentRows,
  type ProposalRow,
  type ProposalValue,
  proposalRows,
} from '../core/bot-proposal';

function title(proposal: BotProposal) {
  const name = proposal.subject ?? t('botProposals.unnamed');
  return match(proposal.change)
    .with({ kind: 'edit_bot' }, () => t('botProposals.editBot'))
    .with({ kind: 'create_bot' }, () => t('botProposals.createBot'))
    .with({ kind: 'join_channel' }, () =>
      t('botProposals.joinChannel', { name })
    )
    .with({ kind: 'enable_skill' }, () =>
      t('botProposals.enableSkill', { name })
    )
    .with({ kind: 'enable_routine' }, () =>
      t('botProposals.enableRoutine', { name })
    )
    .with({ kind: 'set_routine_priority' }, ({ priority }) =>
      priority === 'important'
        ? t('botProposals.routineImportant', { name })
        : t('botProposals.routineNormal', { name })
    )
    .exhaustive();
}

function valueText(value: ProposalValue) {
  return match(value)
    .with({ type: 'text' }, ({ text }) => text || t('botProposals.empty'))
    .with({ type: 'picture' }, ({ url }) => url || t('botProposals.empty'))
    .with({ type: 'channels' }, ({ count }) =>
      count === 'all'
        ? t('botProposals.allChannels')
        : t('botProposals.selectedChannels', { count })
    )
    .with({ type: 'apps' }, ({ names }) =>
      names === 'owner'
        ? t('botProposals.ownerApps')
        : names.join(', ') || t('botProposals.empty')
    )
    .with({ type: 'flag' }, ({ on }) =>
      on ? t('botProposals.on') : t('botProposals.off')
    )
    .exhaustive();
}

function Value(props: { label?: string; value: ProposalValue }) {
  return (
    <div class="grid min-w-0 content-start gap-1 rounded-lg border border-edge-muted px-3 py-2">
      <Show when={props.label}>
        <span class="text-xs text-ink-muted">{props.label}</span>
      </Show>
      <Switch
        fallback={
          <span class="whitespace-pre-wrap break-words text-sm text-ink">
            {valueText(props.value)}
          </span>
        }
      >
        <Match when={props.value.type === 'picture' && props.value.url}>
          {(url) => (
            <img src={url()} alt="" class="size-10 rounded-full object-cover" />
          )}
        </Match>
      </Switch>
    </div>
  );
}

function Rows(props: { rows: ProposalRow[] }) {
  return (
    <For each={props.rows}>
      {(row) => (
        <div class="grid min-w-0 gap-1.5">
          <span class="text-sm font-medium text-ink">
            {t(`botProposals.field_${row.field}`)}
          </span>
          <Show when={row.before} fallback={<Value value={row.after} />}>
            {(before) => (
              <div class="grid min-w-0 gap-2 sm:grid-cols-2">
                <Value label={t('botProposals.before')} value={before()} />
                <Value label={t('botProposals.after')} value={row.after} />
              </div>
            )}
          </Show>
        </div>
      )}
    </For>
  );
}

function Card(props: ParentProps<{ title: string; note: string }>) {
  return (
    <section
      aria-label={props.title}
      class="grid min-w-0 gap-3 rounded-xl border border-edge bg-surface px-4 py-3"
    >
      <div class="grid min-w-0 gap-1">
        <span class="text-sm font-medium text-ink">{props.title}</span>
        <span class="text-sm text-ink-muted">{props.note}</span>
      </div>
      {props.children}
    </section>
  );
}

/** A change a bot asked for, with what it replaces, for its owner to answer. */
export function BotProposalCard(props: {
  proposal: BotProposal;
  answering: boolean;
  /** Why the last answer was refused. */
  refusal?: string;
  onApply(): void;
  onReject(): void;
}) {
  return (
    <Card title={title(props.proposal)} note={t('botProposals.waiting')}>
      <Rows rows={proposalRows(props.proposal)} />
      <Show when={props.refusal}>
        <span role="alert" class="text-sm text-failure">
          {props.refusal}
        </span>
      </Show>
      <div class="flex gap-2">
        <Button
          size="sm"
          variant="primary"
          disabled={props.answering}
          onClick={() => props.onApply()}
        >
          {t('botProposals.apply')}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          disabled={props.answering}
          onClick={() => props.onReject()}
        >
          {t('botProposals.reject')}
        </Button>
      </div>
    </Card>
  );
}

/** A proposal the user's own later edit made void, and what the bot has now. */
export function OutdatedProposalCard(props: {
  proposal: BotProposal;
  current: BotEdit;
  onDismiss(): void;
}) {
  return (
    <Card title={title(props.proposal)} note={t('botProposals.outdated')}>
      <Rows rows={currentRows(props.current)} />
      <div class="flex">
        <Button size="sm" variant="ghost" onClick={() => props.onDismiss()}>
          {t('botProposals.dismiss')}
        </Button>
      </div>
    </Card>
  );
}
