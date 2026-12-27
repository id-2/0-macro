import { type TranslationKey, t } from '@app/lib/i18n';
import CalendarIcon from '@icon/system/regular/calendar.svg';
import ChatIcon from '@icon/system/regular/chat-circle.svg';
import CheckIcon from '@icon/system/regular/check-circle.svg';
import ClockIcon from '@icon/system/regular/clock.svg';
import EnvelopeIcon from '@icon/system/regular/envelope.svg';
import FileIcon from '@icon/system/regular/file-text.svg';
import HashIcon from '@icon/system/regular/hash.svg';
import RobotIcon from '@icon/system/regular/robot.svg';
import SunIcon from '@icon/system/regular/sun.svg';
import { Button, Item } from '@ui';
import {
  type Component,
  createMemo,
  createSignal,
  createUniqueId,
  For,
  Show,
} from 'solid-js';
import { Dynamic } from 'solid-js/web';
import {
  SCENARIO_KINDS,
  type Scenario,
  type ScenarioKind,
  type ScenarioNeed,
  type ScenarioTopic,
} from './catalog';
import { firstScenarios } from './library';

/** A scenario with its texts, ready to show. */
export type ShownScenario = {
  scenario: Scenario;
  title: string;
  text: string;
  /** Picture of a ready bot. */
  picture?: string;
  /** What to connect before it can be used. */
  missing?: { need: ScenarioNeed; service: string };
};

type Glyph = Component<{ class?: string }>;

const KINDS = {
  request: {
    icon: ChatIcon,
    title: 'botScenarios.kind_request',
    hint: 'botScenarios.hint_request',
    action: 'botScenarios.action_request',
  },
  automation: {
    icon: ClockIcon,
    title: 'botScenarios.kind_automation',
    hint: 'botScenarios.hint_automation',
    action: 'botScenarios.action_automation',
  },
  bot: {
    icon: RobotIcon,
    title: 'botScenarios.kind_bot',
    hint: 'botScenarios.hint_bot',
    action: 'botScenarios.action_bot',
  },
} as const satisfies Record<
  ScenarioKind,
  {
    icon: Glyph;
    title: TranslationKey;
    hint: TranslationKey;
    action: TranslationKey;
  }
>;

const TOPIC_ICONS: Record<ScenarioTopic, Glyph> = {
  mail: EnvelopeIcon,
  calendar: CalendarIcon,
  tasks: CheckIcon,
  channels: HashIcon,
  documents: FileIcon,
  personal: SunIcon,
};

type ScenarioActions = {
  /** The message field can take a text now. */
  canInsert: boolean;
  /** The scenario whose automation is being made. */
  pendingId?: string;
  onUse(scenario: Scenario): void;
  onConnect(need: ScenarioNeed): void;
};

function ScenarioRow(props: ScenarioActions & { shown: ShownScenario }) {
  const scenario = () => props.shown.scenario;
  const action = () => t(KINDS[scenario().kind].action);
  const creating = () => props.pendingId === scenario().id;
  const unavailable = () =>
    (scenario().kind === 'request' && !props.canInsert) ||
    (scenario().kind === 'automation' && props.pendingId !== undefined);

  return (
    <Item variant="outlined" class="h-full items-start">
      <Show
        when={props.shown.picture}
        fallback={
          <Item.Icon aria-hidden="true" class="text-ink-muted">
            <Dynamic component={TOPIC_ICONS[scenario().topic]} />
          </Item.Icon>
        }
      >
        {(picture) => (
          <img
            src={picture()}
            alt=""
            class="size-8 shrink-0 rounded-full object-cover"
          />
        )}
      </Show>
      <Item.Content class="self-stretch">
        <Item.Title>{props.shown.title}</Item.Title>
        <Item.Description>{props.shown.text}</Item.Description>
        <div class="mt-auto flex flex-wrap items-center justify-end gap-2 pt-1">
          <Show
            when={props.shown.missing}
            fallback={
              <Button
                variant="secondary"
                size="sm"
                aria-label={t('botScenarios.actionNamed', {
                  action: action(),
                  title: props.shown.title,
                })}
                disabled={unavailable()}
                loading={creating()}
                onClick={() => props.onUse(scenario())}
              >
                {action()}
              </Button>
            }
          >
            {(missing) => (
              <>
                <span class="min-w-0 flex-1 text-xs text-ink-muted">
                  {t('botScenarios.needs', { service: missing().service })}
                </span>
                <Button
                  variant="secondary"
                  size="sm"
                  aria-label={t('botScenarios.connectNamed', {
                    service: missing().service,
                    title: props.shown.title,
                  })}
                  onClick={() => props.onConnect(missing().need)}
                >
                  {t('botScenarios.connect')}
                </Button>
              </>
            )}
          </Show>
        </div>
      </Item.Content>
    </Item>
  );
}

/** Ideas to start a bot's empty chat with, grouped by what choosing one does. */
export function ScenarioList(
  props: ScenarioActions & {
    /** Every scenario on offer, best first. */
    library: readonly Scenario[];
    show(scenario: Scenario): ShownScenario;
  }
) {
  const headingId = createUniqueId();
  const [expanded, setExpanded] = createSignal(false);
  const first = createMemo(() => firstScenarios(props.library));
  const visible = () => (expanded() ? props.library : first());

  return (
    <section
      aria-labelledby={headingId}
      class="@container flex w-full min-w-0 flex-col gap-5"
    >
      <div class="grid gap-1">
        <h2 id={headingId} class="text-base font-semibold text-ink">
          {t('botScenarios.title')}
        </h2>
        <p class="text-sm text-ink-muted">{t('botScenarios.description')}</p>
      </div>
      <For each={SCENARIO_KINDS}>
        {(kind) => {
          const scenarios = createMemo(() =>
            visible().filter((scenario) => scenario.kind === kind)
          );
          const groupId = createUniqueId();
          return (
            <Show when={scenarios().length > 0}>
              <section
                aria-labelledby={groupId}
                class="grid min-w-0 gap-2"
                data-scenario-kind={kind}
              >
                <div class="grid gap-0.5">
                  <h3
                    id={groupId}
                    class="flex items-center gap-2 text-sm font-medium text-ink"
                  >
                    <Dynamic
                      component={KINDS[kind].icon}
                      class="size-4 shrink-0 text-ink-muted"
                    />
                    {t(KINDS[kind].title)}
                  </h3>
                  <p class="text-xs text-ink-muted">{t(KINDS[kind].hint)}</p>
                </div>
                <ul class="grid min-w-0 gap-2 @xl:grid-cols-2">
                  <For each={scenarios()}>
                    {(scenario) => (
                      <li class="min-w-0" data-scenario={scenario.id}>
                        <ScenarioRow {...props} shown={props.show(scenario)} />
                      </li>
                    )}
                  </For>
                </ul>
              </section>
            </Show>
          );
        }}
      </For>
      <Show when={props.library.length > first().length}>
        <Button
          variant="ghost"
          size="md"
          class="self-center"
          aria-expanded={expanded()}
          onClick={() => setExpanded(!expanded())}
        >
          {expanded()
            ? t('botScenarios.showFewer')
            : t('botScenarios.showMore')}
        </Button>
      </Show>
    </section>
  );
}
