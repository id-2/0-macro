// Skill catalog browser view for `rox.skills-pstack`.
import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Input,
  Tabs,
  ToggleSwitch,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createSignal, For, Show } from 'solid-js';
import { filterSkills, getPackInstructions, listPackSkills } from './model';

export function SettingsPage(props: ComponentProps) {
  const skills = listPackSkills();
  const instructions = getPackInstructions();
  const compactList = useHostSetting<boolean>(
    props.host,
    'compact-list',
    false
  );
  const [activeTab, setActiveTab] = createSignal<'skills' | 'instructions'>(
    'skills'
  );
  const [query, setQuery] = createSignal('');
  const [expandedId, setExpandedId] = createSignal<string | null>(null);

  const visibleSkills = () => filterSkills(skills, query());

  const toggleExpand = (id: string) => {
    setExpandedId((current) => (current === id ? null : id));
  };

  return (
    <section
      class="flex flex-col gap-3 text-sm text-ink"
      data-testid="skills-pstack-settings"
    >
      <Card variant="outlined">
        <Card.Header>
          <div class="flex flex-wrap items-center justify-between gap-2">
            <Card.Title>{props.host.ui.t('panel_settings')}</Card.Title>
            <Badge variant="accent" size="xs">
              {props.host.ui.t('ui_skill_count', { count: skills.length })}
            </Badge>
          </div>
          <Card.Description>
            {props.host.ui.t('help_overview')}
          </Card.Description>
        </Card.Header>
        <Card.Body class="flex flex-col gap-3">
          <div
            class="rounded-lg border border-edge-muted bg-surface p-2.5 text-xs text-ink-muted"
            data-testid="skills-pstack-notice"
          >
            {props.host.ui.t('ui_toggles_notice')}
          </div>

          <Tabs
            aria-label={props.host.ui.t('panel_settings')}
            size="sm"
            value={activeTab()}
            onChange={(value: 'skills' | 'instructions') => setActiveTab(value)}
            options={[
              { value: 'skills', label: props.host.ui.t('ui_tab_skills') },
              {
                value: 'instructions',
                label: props.host.ui.t('ui_tab_instructions'),
              },
            ]}
          />

          <Show
            when={activeTab() === 'skills'}
            fallback={
              <Show when={instructions}>
                {(item) => (
                  <Card variant="filled">
                    <Card.Header>
                      <div class="flex items-center justify-between gap-2">
                        <Card.Title>
                          {props.host.ui.t(item().titleKey)}
                        </Card.Title>
                        <Badge variant="secondary" size="xs">
                          {item().textBytes} B
                        </Badge>
                      </div>
                    </Card.Header>
                    <Card.Body>
                      <p
                        class="whitespace-pre-wrap text-xs text-ink"
                        data-testid="skills-pstack-instructions"
                      >
                        {item().text}
                      </p>
                    </Card.Body>
                  </Card>
                )}
              </Show>
            }
          >
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div class="min-w-0 flex-1">
                <Input
                  value={query()}
                  placeholder={props.host.ui.t('ui_search_placeholder')}
                  aria-label={props.host.ui.t('ui_search_placeholder')}
                  onInput={(
                    event: InputEvent & { currentTarget: HTMLInputElement }
                  ) => setQuery(event.currentTarget.value)}
                />
              </div>
              <ToggleSwitch
                size="sm"
                checked={compactList.value()}
                label={props.host.ui.t('setting_compact-list_label')}
                onChange={(checked: boolean) => {
                  void compactList.set(checked);
                }}
              />
            </div>

            <Show
              when={visibleSkills().length > 0}
              fallback={
                <EmptyStatePanel
                  centered
                  class="py-4"
                  description={props.host.ui.t('ui_search_empty')}
                />
              }
            >
              <div class="flex flex-col gap-2">
                <For each={visibleSkills()}>
                  {(skill) => {
                    const isExpanded = () => expandedId() === skill.id;
                    return (
                      <Card
                        variant="outlined"
                        data-testid={`pstack-skill-card-${skill.id}`}
                      >
                        <Card.Header>
                          <div class="flex flex-wrap items-center justify-between gap-2">
                            <div class="flex flex-wrap items-center gap-2">
                              <Card.Title>
                                {props.host.ui.t(skill.titleKey)}
                              </Card.Title>
                              <Badge variant="outline" size="xs">
                                {skill.name}
                              </Badge>
                              <Badge variant="success" size="xs">
                                {props.host.ui.t('ui_status_active')}
                              </Badge>
                            </div>
                            <Button
                              variant="secondary"
                              size="xs"
                              data-testid={`pstack-skill-toggle-${skill.id}`}
                              onClick={() => toggleExpand(skill.id)}
                            >
                              {isExpanded()
                                ? props.host.ui.t('ui_hide_preview')
                                : props.host.ui.t('ui_show_preview')}
                            </Button>
                          </div>
                          <Show when={!compactList.value() || isExpanded()}>
                            <Card.Description>
                              {skill.description}
                            </Card.Description>
                          </Show>
                        </Card.Header>
                        <Show when={isExpanded()}>
                          <Card.Body>
                            <pre
                              class="overflow-x-auto whitespace-pre-wrap rounded-lg border border-edge-muted bg-surface p-2.5 font-mono text-xs text-ink"
                              data-testid={`pstack-skill-markdown-${skill.id}`}
                            >
                              {skill.markdown}
                            </pre>
                          </Card.Body>
                        </Show>
                      </Card>
                    );
                  }}
                </For>
              </div>
            </Show>
          </Show>
        </Card.Body>
      </Card>
    </section>
  );
}
