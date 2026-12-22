import { pickText } from '@app/features/extensions/core/localized';
import { interfaceLanguage, t } from '@app/lib/i18n';
import { createMemo, Show } from 'solid-js';
import { match } from 'ts-pattern';
import type { Scenario } from './catalog';
import { missingNeed, scenarioLibrary } from './library';
import { ScenarioList, type ShownScenario } from './scenario-list';
import { serviceName, useScenarioSource } from './scenario-source';

export type BotScenariosProps = {
  botId: string;
  /** Puts a text in the chat's message field. Absent while it can't take one. */
  onInsert: ((text: string) => void) | undefined;
};

/** The scenario library over the app's services. Nothing for a bot that is
 *  not the viewer's own, or that is paused and answers nobody. */
export function BotScenarios(props: BotScenariosProps) {
  const source = useScenarioSource(() => props.botId);
  const library = createMemo(() => scenarioLibrary(source.library()));

  const texts = (scenario: Scenario) =>
    match(scenario)
      .with({ kind: 'request' }, ({ id }) => ({
        title: t(`botScenarios.request_${id}`),
        text: t(`botScenarios.request_${id}_text`),
      }))
      .with({ kind: 'automation' }, ({ id }) => ({
        title: t(`botScenarios.automation_${id}`),
        text: t(`botScenarios.automation_${id}_about`),
      }))
      .with({ kind: 'bot' }, ({ id }) => {
        const template = source.template(id);
        return {
          title: template ? pickText(template.name, interfaceLanguage()) : id,
          text: template
            ? pickText(template.description, interfaceLanguage())
            : '',
          picture: template?.avatar,
        };
      })
      .exhaustive();

  const show = (scenario: Scenario): ShownScenario => {
    const need = missingNeed(scenario, source.library().services);
    return {
      scenario,
      ...texts(scenario),
      missing: need && { need, service: serviceName(need) },
    };
  };

  const use = (scenario: Scenario) =>
    match(scenario)
      .with({ kind: 'request' }, ({ id }) =>
        props.onInsert?.(t(`botScenarios.request_${id}_text`))
      )
      .with({ kind: 'automation' }, source.setUp)
      .with({ kind: 'bot' }, ({ id }) => source.openTemplate(id))
      .exhaustive();

  return (
    <Show when={source.bot() && !source.bot()?.pausedAt}>
      <ScenarioList
        library={library()}
        show={show}
        canInsert={props.onInsert !== undefined}
        pendingId={source.pendingId()}
        onUse={use}
        onConnect={source.connect}
      />
    </Show>
  );
}
