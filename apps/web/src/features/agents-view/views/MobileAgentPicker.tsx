import { interfaceLanguage } from '@app/lib/i18n';
import { t } from '@app/lib/i18n';
import { MobileDrawer } from '@components/app/mobile/MobileDrawer';
import {
  buildModelCatalog,
  matchesModelQuery,
} from '@core/component/AI/component/input/modelCatalog';
import { ModelIcon } from '@core/component/AI/component/ProviderIcon';
import { modelLabel } from '@core/component/AI/constant/model-label';
import ArrowLeft from '@icon/system/regular/arrow-left.svg';
import CaretRight from '@icon/system/regular/caret-right.svg';
import Check from '@icon/system/regular/check.svg';
import MagnifyingGlass from '@icon/system/regular/magnifying-glass.svg';
import Plus from '@icon/system/regular/plus.svg';
import SquaresFour from '@icon/system/regular/squares-four.svg';
import { Button } from '@ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import { AgentIcon } from '../components/AgentGlyph';
import { AgentPickerIdentity } from '../components/AgentPickerIdentity';
import { MenuRowsSkeleton } from '../components/menu-rows-skeleton';
import { agentPickerGroups } from '../core/agent-picker-groups';
import { ROX_PERSONA_ID, type RosterAgent } from '../core/roster';
import { createComposerModels } from '../queries/composer-models';
import type { AgentPickerProps } from './AgentPicker';

/** A single sheet drills into models without hover menus or offscreen submenus. */
export function MobileAgentPicker(props: AgentPickerProps) {
  const [open, setOpen] = createSignal(false);
  const [query, setQuery] = createSignal('');
  const [showAll, setShowAll] = createSignal(false);
  let searchInput: HTMLInputElement | undefined;
  const [browsing, setBrowsing] = createSignal<RosterAgent>();
  const macro = () => props.agents.find((agent) => agent.id === ROX_PERSONA_ID);
  const catalog = createComposerModels(() => browsing() ?? macro());
  const model = () => props.modelOverride ?? props.selected?.defaultModel;
  const tr = (ru: string, en: string) =>
    interfaceLanguage() === 'en' ? en : ru;
  const label = () =>
    props.selected?.id === ROX_PERSONA_ID
      ? modelLabel(model())
<<<<<<< HEAD
      : (props.selected?.name ?? tr('Выбрать агента', 'Choose agent'));
||||||| 969dd62ca1
      : (props.selected?.name ?? 'Choose agent');
=======
      : (props.selected?.name ?? t('agentsView.chooseAgent'));
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
  const matches = (text: string) =>
    text.toLocaleLowerCase().includes(query().trim().toLocaleLowerCase());
  const suggestedLabel = () => tr('Рекомендуемые', 'Suggested');
  const modelSections = createMemo(() => {
    const options = catalog.models().map((option) => ({
      id: option.id,
      label: modelLabel(option.id, option.name, option.description),
      group: option.group ?? undefined,
    }));
    const { frontier, providers } = buildModelCatalog(options, true);
    const search = query().trim().toLowerCase();
    return (
      showAll() || search || frontier.length === 0
<<<<<<< HEAD
        ? providers
        : [{ label: suggestedLabel(), options: frontier }]
||||||| 969dd62ca1
        ? providers
        : [{ label: 'Suggested', options: frontier }]
=======
        ? providers.map((section) => ({ ...section, suggested: false }))
        : [
            {
              label: t('agentControls.suggested'),
              options: frontier,
              suggested: true,
            },
          ]
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    )
      .map((section) => ({
        label: section.label,
        suggested: section.suggested,
        options: section.options.filter((option) =>
          matchesModelQuery(option, search)
        ),
      }))
      .filter((section) => section.options.length > 0);
  });
  const groups = () =>
    agentPickerGroups(
      props.agents.filter((agent) =>
        matches(`${agent.name} ${agent.runtime.label}`)
      )
    );
  const searchLabel = () =>
    browsing() || showAll()
<<<<<<< HEAD
      ? tr('Поиск моделей', 'Search models')
||||||| 969dd62ca1
      ? 'Search models'
=======
      ? t('agentControls.searchModels')
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
      : macro()
<<<<<<< HEAD
        ? tr('Поиск агентов и моделей', 'Search agents and models')
        : tr('Поиск агентов', 'Search agents');
||||||| 969dd62ca1
        ? 'Search agents and models'
        : 'Search agents';
=======
        ? t('agentControls.searchAgentsModels')
        : t('agentsView.searchAgents');
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
  const changeOpen = (next: boolean) => {
    setOpen(next);
    if (!next) {
      setQuery('');
      setBrowsing(undefined);
      setShowAll(false);
    }
  };
  const choose = (agent: RosterAgent, model?: string) => {
    props.onSelect(agent, model);
    changeOpen(false);
  };
  const browse = (agent?: RosterAgent) => {
    setQuery('');
    setBrowsing(agent);
    setShowAll(false);
    searchInput?.focus();
  };
  return (
    <MobileDrawer
      side="bottom"
      open={open()}
      onOpenChange={changeOpen}
      restoreFocus={!!props.onCloseAutoFocus}
      onFinalFocus={props.onCloseAutoFocus}
    >
      <MobileDrawer.Trigger
        as={Button}
        variant="ghost"
        size="sm"
<<<<<<< HEAD
        aria-label={tr('Агент', 'Agent')}
||||||| 969dd62ca1
        aria-label="Agent"
=======
        aria-label={t('agentsView.agentPicker')}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
        title={label()}
        class={
          props.showModelLabel
            ? 'h-[34px] max-w-full min-w-0 gap-1.5 rounded-full px-2 text-ink-muted'
            : 'size-[34px] shrink-0 rounded-full p-0 text-ink-muted'
        }
        // Let click open the sheet before any native focus can move the trigger.
        // Physical iOS devices also send mousedown after a cancelled pointerdown.
        onPointerDown={(event: PointerEvent) => event.preventDefault()}
        onMouseDown={(event: MouseEvent) => event.preventDefault()}
      >
        {/* Icon only on a phone; the title and the sheet name the choice. */}
        <Show
          when={props.selected?.id !== ROX_PERSONA_ID && props.selected}
          fallback={<ModelIcon model={model()} class="size-[18px]" />}
        >
          {(agent) => <AgentIcon agent={agent()} class="size-[18px]" />}
        </Show>
        <Show when={props.showModelLabel}>
          <span class="min-w-0 truncate">{modelLabel(model())}</span>
        </Show>
      </MobileDrawer.Trigger>
      <MobileDrawer.Portal>
        <MobileDrawer.Overlay />
<<<<<<< HEAD
        <MobileDrawer.Content
          aria-label={tr(
            'Выберите агента или модель',
            'Choose an agent or model'
          )}
        >
||||||| 969dd62ca1
        <MobileDrawer.Content aria-label="Choose an agent or model">
=======
        <MobileDrawer.Content aria-label={t('agentControls.modelSelector')}>
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
          <MobileDrawer.Handle />
          <div class="flex items-center gap-2 px-4 pb-3">
            <Show when={browsing() || showAll()}>
              <Button
                aria-label={
                  showAll()
<<<<<<< HEAD
                    ? tr('Назад к рекомендуемым', 'Back to Suggested')
                    : tr('Назад к агентам', 'Back to agents')
                }
                tooltip={
                  showAll()
                    ? tr('Назад к рекомендуемым', 'Back to Suggested')
                    : tr('Назад к агентам', 'Back to agents')
||||||| 969dd62ca1
                aria-label={showAll() ? 'Back to Suggested' : 'Back to agents'}
                tooltip={showAll() ? 'Back to Suggested' : 'Back to agents'}
=======
                    ? t('agentsView.backToSuggested')
                    : t('agentsView.backToAgents')
                }
                tooltip={
                  showAll()
                    ? t('agentsView.backToSuggested')
                    : t('agentsView.backToAgents')
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
                }
                variant="ghost"
                size="icon-md"
                onClick={() => {
                  if (showAll()) {
                    setShowAll(false);
                    setQuery('');
                    searchInput?.focus();
                  } else browse();
                }}
              >
                <ArrowLeft class="size-4 touch:size-6 shrink-0 pointer-events-none" />
              </Button>
            </Show>
            <h2 class="min-w-0 flex-1 truncate font-medium">
              {showAll()
<<<<<<< HEAD
                ? tr('Все модели', 'All models')
||||||| 969dd62ca1
                ? 'All models'
=======
                ? t('agentControls.allModels')
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
                : (browsing()?.name ??
                  (macro()
<<<<<<< HEAD
                    ? tr('Агенты и модели', 'Agents and models')
                    : tr('Выберите агента', 'Choose an agent')))}
||||||| 969dd62ca1
                  (macro() ? 'Agents and models' : 'Choose an agent'))}
=======
                    ? t('agentsView.agentsAndModels')
                    : t('agentsView.chooseAnAgent')))}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
            </h2>
            <Show when={browsing()}>
              {(agent) => (
                <Button
                  variant="ghost"
                  size="sm"
<<<<<<< HEAD
                  aria-label={tr(
                    `Использовать по умолчанию: ${agent().name}`,
                    `Use ${agent().name} default`
                  )}
||||||| 969dd62ca1
                  aria-label={`Use ${agent().name} default`}
=======
                  aria-label={t('agentsView.useAgentDefault', {
                    agent: agent().name,
                  })}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
                  onClick={() => choose(agent())}
                >
<<<<<<< HEAD
                  {tr('По умолчанию', 'Use default')}
||||||| 969dd62ca1
                  Use default
=======
                  {t('agentsView.useDefault')}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
                </Button>
              )}
            </Show>
          </div>
          <div class="mx-4 mb-2 flex h-9 shrink-0 items-center gap-2 px-3">
            <MagnifyingGlass
              aria-hidden="true"
              class="size-4 shrink-0 text-ink-extra-muted"
            />
            <input
              ref={searchInput}
              aria-label={searchLabel()}
              placeholder={searchLabel()}
              value={query()}
              onInput={(event) => setQuery(event.currentTarget.value)}
              class="h-full min-w-0 w-full border-0 bg-transparent p-0 text-base outline-none placeholder:text-ink-extra-muted"
            />
          </div>
          <MobileDrawer.ScrollBody class="gap-1">
            <Show when={browsing() ?? macro()}>
              <For each={modelSections()}>
                {(section) => (
                  <div>
                    <MobileDrawer.Label class="px-4 pb-1 font-medium text-ink-muted">
                      {section.label}
                    </MobileDrawer.Label>
                    <MobileDrawer.Section
                      class="rounded-none bg-transparent p-0"
                      role="group"
                      aria-label={section.label}
                    >
                      <For each={section.options}>
                        {(option) => (
                          <MobileDrawer.Item
                            disabled={Boolean(
                              (browsing() ?? macro())?.unavailableReason
                            )}
                            onClick={() => {
                              const agent = browsing() ?? macro();
                              if (agent) choose(agent, option.id);
                            }}
                          >
                            <ModelIcon model={option.id} />
                            <span class="min-w-0 flex-1 whitespace-normal wrap-anywhere">
                              {option.label}
                            </span>
                            <Show
                              when={
                                props.selected?.id ===
                                  (browsing() ?? macro())?.id &&
                                model() === option.id
                              }
                            >
                              <Check class="size-4 text-accent" />
                            </Show>
                          </MobileDrawer.Item>
                        )}
                      </For>
                    </MobileDrawer.Section>
                  </div>
                )}
              </For>
              <Show
                when={
                  !showAll() &&
                  !query() &&
<<<<<<< HEAD
                  modelSections().some(
                    (section) => section.label === suggestedLabel()
                  )
||||||| 969dd62ca1
                  modelSections().some(
                    (section) => section.label === 'Suggested'
                  )
=======
                  modelSections().some((section) => section.suggested)
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
                }
              >
                <MobileDrawer.Section class="rounded-none bg-transparent p-0">
                  <MobileDrawer.Item
                    onClick={() => {
                      setShowAll(true);
                      searchInput?.focus();
                    }}
                  >
                    <SquaresFour class="size-4 shrink-0 text-ink-muted" />
<<<<<<< HEAD
                    <span class="flex-1">
                      {tr('Ещё модели', 'More models')}
                    </span>
||||||| 969dd62ca1
                    <span class="flex-1">More models</span>
=======
                    <span class="flex-1">{t('agentControls.moreModels')}</span>
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
                    <CaretRight class="size-4" />
                  </MobileDrawer.Item>
                </MobileDrawer.Section>
              </Show>
              <Show when={modelSections().length === 0}>
                <p role="status" class="px-4 py-3 text-sm text-ink-muted">
                  {query()
<<<<<<< HEAD
                    ? tr('Подходящих моделей нет', 'No matching models')
||||||| 969dd62ca1
                  {query() ? 'No matching models' : catalog.message()}
=======
                    ? t('agentsView.noMatchingModels')
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
                    : catalog.message()}
                </p>
              </Show>
            </Show>
            <Show when={!browsing() && !showAll()}>
              <For each={groups()}>
                {(group) => (
                  <div>
                    <MobileDrawer.Label class="px-4 pb-1 font-medium text-ink-muted">
                      {group.label}
                    </MobileDrawer.Label>
                    <MobileDrawer.Section
                      class="rounded-none bg-transparent p-0"
                      role="group"
                      aria-label={group.label}
                    >
                      <For each={group.agents}>
                        {(agent) => (
                          <div class="flex items-center">
                            <MobileDrawer.Item
                              class="min-w-0 flex-1"
                              disabled={Boolean(
                                agent.unavailableReason && !agent.connectLabel
                              )}
                              onClick={() => {
                                if (agent.unavailableReason) {
                                  changeOpen(false);
                                  props.onConnect(agent);
                                } else choose(agent);
                              }}
                            >
                              <AgentPickerIdentity
                                agent={agent}
                                selected={props.selected?.id === agent.id}
                                model={
                                  props.selected?.id === agent.id
                                    ? props.modelOverride
                                    : undefined
                                }
                              />
                            </MobileDrawer.Item>
                            <Show when={!agent.unavailableReason}>
                              <Button
<<<<<<< HEAD
                                aria-label={tr(
                                  `Модели для ${agent.name}`,
                                  `Models for ${agent.name}`
                                )}
                                tooltip={tr(
                                  `Модели для ${agent.name}`,
                                  `Models for ${agent.name}`
                                )}
||||||| 969dd62ca1
                                aria-label={`Models for ${agent.name}`}
                                tooltip={`Models for ${agent.name}`}
=======
                                aria-label={t('agentsView.modelsFor', {
                                  agent: agent.name,
                                })}
                                tooltip={t('agentsView.modelsFor', {
                                  agent: agent.name,
                                })}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
                                variant="ghost"
                                size="icon-md"
                                class="mr-1 size-11 shrink-0"
                                onClick={() => browse(agent)}
                              >
                                <CaretRight class="size-4 touch:size-6 shrink-0 pointer-events-none" />
                              </Button>
                            </Show>
                          </div>
                        )}
                      </For>
                    </MobileDrawer.Section>
                  </div>
                )}
              </For>
              <Show when={!props.loading && !macro() && groups().length === 0}>
                <p role="status" class="px-4 py-3 text-sm text-ink-muted">
                  {query()
<<<<<<< HEAD
                    ? tr('Подходящих агентов нет', 'No matching agents')
                    : tr('Нет доступных агентов', 'No agents available')}
||||||| 969dd62ca1
                  {query() ? 'No matching agents' : 'No agents available'}
=======
                    ? t('agentsView.noMatchingAgents')
                    : t('agentsView.noAgents')}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
                </p>
              </Show>
              <Show when={props.loading}>
                <MenuRowsSkeleton
<<<<<<< HEAD
                  label={tr('Загрузка агентов', 'Loading agents')}
||||||| 969dd62ca1
                  label="Loading agents"
=======
                  label={t('agentsView.loadingAgents')}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
                  leading="avatar"
                  class="px-2"
                />
              </Show>
            </Show>
            <div class="flex justify-end px-4 pt-1">
              <Button
                variant="secondary"
                size="sm"
                class="gap-1.5"
                onClick={() => {
                  changeOpen(false);
                  props.onCreate();
                }}
              >
                <Plus class="size-4" />
<<<<<<< HEAD
                {tr('Создать агента', 'Create agent')}
||||||| 969dd62ca1
                Create agent
=======
                {t('agentsView.createAgent')}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
              </Button>
            </div>
          </MobileDrawer.ScrollBody>
        </MobileDrawer.Content>
      </MobileDrawer.Portal>
    </MobileDrawer>
  );
}
