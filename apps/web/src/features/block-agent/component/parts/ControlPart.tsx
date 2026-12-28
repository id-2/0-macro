/**
 * A control the user issued mid-session: model switch, compaction, stop.
 *
 * A rejection is half the message. A runtime that refuses a control answers
 * with a JSON-RPC error the fold records as `rejected` — most often a model
 * the harness advertised but cannot actually run — and that line has to say
 * so, carrying the runtime's own words. Everything short of a rejection
 * reads as done: the fold speculates the control, so naming a separate
 * in-progress state would only make the switch look slower than it is.
 */

import { t } from '@app/lib/i18n';
import { modelLabel } from '@core/component/AI/constant/model-label';
import type { MessagePart } from '@service-agent-fold/generated/types';
import { match, P } from 'ts-pattern';
import { ActionLine } from '../../ui';

type ControlPartData = Extract<MessagePart, { kind: 'control' }>;

/** What to call the control, in each of the three outcomes. */
function label(part: ControlPartData): string {
  return (
    match([part.control, part.outcome] as const)
      // A model switch reads as done the instant it is issued; only a
      // runtime refusal, after the fact, reads differently.
      .with(
        [{ kind: 'set_model' }, { kind: P.union('pending', 'accepted') }],
        ([control]) =>
          t('agentSession.modelSet', { model: modelLabel(control.model) })
      )
      .with([{ kind: 'set_model' }, { kind: 'rejected' }], ([control]) =>
        t('agentSession.modelNotSet', { model: modelLabel(control.model) })
      )
      .with([{ kind: 'set_config_option' }, { kind: 'pending' }], ([control]) =>
        t('agentSession.settingOption', {
          option: configLabel(control.config_id),
          value: String(control.value),
        })
      )
      .with(
        [{ kind: 'set_config_option' }, { kind: 'accepted' }],
        ([control]) =>
          t('agentSession.optionSet', {
            option: configLabel(control.config_id),
            value: String(control.value),
          })
      )
      .with(
        [{ kind: 'set_config_option' }, { kind: 'rejected' }],
        ([control]) =>
          t('agentSession.optionNotSet', {
            option: configLabel(control.config_id),
            value: String(control.value),
          })
      )
      .with([{ kind: 'compact' }, { kind: 'pending' }], () =>
        t('agentSession.compacting')
      )
      .with([{ kind: 'compact' }, { kind: 'accepted' }], () =>
        t('agentSession.compacted')
      )
      .with([{ kind: 'compact' }, { kind: 'rejected' }], () =>
        t('agentSession.notCompacted')
      )
      // A stop is acknowledged the moment it is issued — nothing answers it, so
      // it has no pending state worth naming and cannot be refused.
      .with([{ kind: 'stop' }, { kind: 'rejected' }], () =>
        t('agentSession.notStopped')
      )
      .with([{ kind: 'stop' }, { kind: 'pending' }], () =>
        t('agentSession.stopped')
      )
      .with([{ kind: 'stop' }, { kind: 'accepted' }], () =>
        t('agentSession.stopped')
      )
      .exhaustive()
  );
}

function configLabel(configId: string): string {
  if (configId === 'reasoning_effort') return t('agentSession.reasoningEffort');
  return configId.replaceAll('_', ' ');
}

export function ControlPart(props: { part: ControlPartData }) {
  const rejection = () =>
    props.part.outcome.kind === 'rejected'
      ? props.part.outcome.message
      : undefined;

  return (
    <ActionLine
      label={label(props.part)}
      failed={rejection() !== undefined}
      detail={rejection()}
    />
  );
}
