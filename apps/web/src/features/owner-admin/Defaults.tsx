import { HomeLayoutEditor } from '@app/features/home/bento/HomeLayoutEditor';
import {
  createMemo,
  createSignal,
  createUniqueId,
  For,
  type JSX,
  Show,
} from 'solid-js';
import { createStore, produce } from 'solid-js/store';
import type { OwnerReason } from './client';
import { ReasonSelect } from './controls';
import { DefaultsCommand } from './DefaultsCommand';
import {
  type DefaultsAreas,
  type DefaultsPage,
  homeDraft,
  modelsDraft,
  type PluginInstalls,
  parseDefaults,
  pluginsDraft,
  type SharedSkill,
  type SkillState,
  skillState,
  skillsDraft,
  spacesDraft,
  themesDraft,
} from './defaults-model';
import {
  bundledPlugins,
  modelName,
  modelOptions,
  type Named,
  spaceName,
  spaceOptions,
  themeName,
  themeOptions,
  widgetName,
} from './defaults-names';
import {
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import { PublishSkill } from './PublishSkill';
import { formatCount, OwnerTime } from './present';

type EditorProps<Name extends keyof DefaultsAreas> = {
  current: DefaultsAreas[Name];
  reason: OwnerReason;
  onApplied: () => void;
};

/** One setting for everyone: whom it reaches, what is set, and its editor. */
function DefaultsCard(props: {
  title: string;
  scope: string;
  area: { revision: number; changed_at?: string | null };
  summary: JSX.Element;
  editor: (close: () => void) => JSX.Element;
}) {
  const titleId = createUniqueId();
  const [editing, setEditing] = createSignal(false);
  let editButton: HTMLButtonElement | undefined;
  const close = () => {
    setEditing(false);
    editButton?.focus();
  };
  return (
    <article class="owner-card owner-stack" aria-labelledby={titleId}>
      <h3 id={titleId}>{props.title}</h3>
      <p class="owner-note">{props.scope}</p>
      <dl class="owner-kv">
        <div>
          <dt>Сейчас</dt>
          <dd>{props.summary}</dd>
        </div>
        <div>
          <dt>Изменено</dt>
          <dd>
            <OwnerTime
              value={props.area.changed_at}
              empty={<span class="owner-note">Ещё не меняли</span>}
            />
          </dd>
        </div>
      </dl>
      <div class="owner-row-actions owner-actions-inline">
        <button
          type="button"
          class="owner-btn"
          ref={editButton}
          aria-expanded={editing()}
          aria-label={`${editing() ? 'Закрыть' : 'Изменить'}: ${props.title}`}
          onClick={() => setEditing((open) => !open)}
        >
          {editing() ? 'Закрыть' : 'Изменить'}
        </button>
      </div>
      {/* Keyed by revision: a saved setting starts a fresh form. */}
      <Show when={editing() && props.area.revision} keyed>
        <div class="owner-stack">{props.editor(close)}</div>
      </Show>
    </article>
  );
}

function NameList(props: {
  label: string;
  names: readonly string[];
  empty: string;
}) {
  return (
    <Show when={props.names.length > 0} fallback={props.empty}>
      {props.label}: {props.names.join(', ')}
    </Show>
  );
}

const SEARCH_FROM = 12;

/** Which of the options stay offered. The value holds the ones that do not. */
function OfferList(props: {
  label: string;
  options: readonly (Named & { note?: string })[];
  excluded: readonly string[];
  onChange: (excluded: string[]) => void;
}) {
  const [search, setSearch] = createSignal('');
  const shown = createMemo(() => {
    const query = search().trim().toLowerCase();
    return props.options.filter(
      ({ id, name }) =>
        name.toLowerCase().includes(query) || id.toLowerCase().includes(query)
    );
  });
  const toggle = (id: string, offered: boolean) => {
    const rest = props.excluded.filter((other) => other !== id);
    props.onChange(offered ? rest : [...rest, id]);
  };
  return (
    <fieldset class="owner-fieldset">
      <legend>{props.label}</legend>
      <Show when={props.options.length > SEARCH_FROM}>
        <input
          type="search"
          class="owner-search"
          aria-label={`Найти: ${props.label}`}
          placeholder="Найти по названию"
          value={search()}
          onInput={(event) => setSearch(event.currentTarget.value)}
        />
      </Show>
      <div class="owner-app-grid owner-offer-list">
        <For each={shown()} fallback={<p class="owner-note">Не найдено</p>}>
          {(option) => (
            <label class="owner-app-chip" title={option.id}>
              <input
                type="checkbox"
                checked={!props.excluded.includes(option.id)}
                onChange={(event) =>
                  toggle(option.id, event.currentTarget.checked)
                }
              />
              <span>
                {option.name}
                <Show when={option.note}>
                  <span class="owner-note"> {option.note}</span>
                </Show>
              </span>
            </label>
          )}
        </For>
      </div>
    </fieldset>
  );
}

function SpacesEditor(props: EditorProps<'spaces'>) {
  const [hidden, setHidden] = createSignal<readonly string[]>(
    props.current.value.hidden ?? []
  );
  return (
    <>
      <OfferList
        label="Показывать в меню"
        options={spaceOptions()}
        excluded={hidden()}
        onChange={setHidden}
      />
      <DefaultsCommand
        draft={spacesDraft(props.current, hidden())}
        reason={props.reason}
        consequences="Пространство без отметки исчезнет из меню у всех, в том числе у тех, кто его закрепил. Данные и права остаются, прямые ссылки открываются. «Главная» остаётся всегда. Приложение узнаёт об изменении при следующем открытии."
        onApplied={props.onApplied}
      />
    </>
  );
}

function PluginsEditor(
  props: EditorProps<'plugins'> & {
    installs: readonly PluginInstalls[] | null | undefined;
  }
) {
  const [unavailable, setUnavailable] = createSignal<readonly string[]>(
    props.current.value.unavailable ?? []
  );
  const options = createMemo(() => {
    const bundled = bundledPlugins();
    const known = new Set(bundled.map(({ id }) => id));
    const others = [
      ...(props.installs ?? []).map((install) => install.package_id),
      ...(props.current.value.unavailable ?? []),
    ].filter((id) => !known.has(id));
    const installed = new Map(
      props.installs?.map((install) => [install.package_id, install])
    );
    return [
      ...bundled,
      ...[...new Set(others)].map((id) => ({ id, name: id })),
    ].map((plugin) => {
      const install = installed.get(plugin.id);
      return {
        ...plugin,
        note: install
          ? `установок: ${formatCount(install.installed)}, включено: ${formatCount(install.enabled)}`
          : undefined,
      };
    });
  });
  return (
    <>
      <Show when={!props.installs}>
        <OwnerUnknown
          label="Число установок не подсчитано"
          note="Подсчёт не уложился в отведённое время"
        />
      </Show>
      <OfferList
        label="Доступные плагины"
        options={options()}
        excluded={unavailable()}
        onChange={setUnavailable}
      />
      <DefaultsCommand
        draft={pluginsDraft(props.current, unavailable())}
        reason={props.reason}
        consequences="Плагин без отметки перестанет работать у всех, у кого он установлен, и его нельзя будет включить. Установки и данные сохранятся: верните отметку, и он снова заработает там, где был включён. Отметка сама ничего не устанавливает и не включает."
        onApplied={props.onApplied}
      />
    </>
  );
}

function ThemesEditor(props: EditorProps<'themes'>) {
  const [form, setForm] = createStore({
    light: props.current.value.light ?? '',
    dark: props.current.value.dark ?? '',
    unavailable: [...(props.current.value.unavailable ?? [])],
  });
  const options = themeOptions();
  const starting = (mode: 'light' | 'dark', label: string) => (
    <label>
      {label}
      <select
        value={form[mode]}
        onChange={(event) => setForm(mode, event.currentTarget.value)}
      >
        <option value="">Встроенная</option>
        <For each={options.filter((theme) => theme.mode === mode)}>
          {(theme) => <option value={theme.id}>{theme.name}</option>}
        </For>
      </select>
    </label>
  );
  return (
    <>
      <div class="owner-form owner-form-grid">
        {starting('light', 'Начальная светлая тема')}
        {starting('dark', 'Начальная тёмная тема')}
      </div>
      <OfferList
        label="Предлагать темы"
        options={options}
        excluded={form.unavailable}
        onChange={(excluded) => setForm('unavailable', excluded)}
      />
      <DefaultsCommand
        draft={themesDraft(props.current, form)}
        reason={props.reason}
        consequences="Начальную тему увидят те, кто не выбирал свою. Новые пользователи открывают Rox в светлой теме, тёмная начальная видна при тёмном или системном режиме. Тема без отметки пропадёт из выбора, но останется у тех, кто ею уже пользуется."
        onApplied={props.onApplied}
      />
    </>
  );
}

function ModelsEditor(props: EditorProps<'models'>) {
  const [chat, setChat] = createSignal(props.current.value.chat ?? '');
  const options = createMemo(() => {
    const known = modelOptions();
    const saved = props.current.value.chat;
    return !saved || known.some(({ id }) => id === saved)
      ? known
      : [...known, { id: saved, name: saved }];
  });
  return (
    <>
      <div class="owner-form">
        <label>
          Модель нового чата с Rox
          <select
            value={chat()}
            onChange={(event) => setChat(event.currentTarget.value)}
          >
            <option value="">Как встроено, по тарифу</option>
            <For each={options()}>
              {(model) => <option value={model.id}>{model.name}</option>}
            </For>
          </select>
        </label>
      </div>
      <DefaultsCommand
        draft={modelsDraft(props.current, chat())}
        reason={props.reason}
        consequences="С этой модели начнут новые чаты те, кто ещё не выбирал модель. Если тариф человека её не даёт, чат начнётся с доступной ему модели. Лимиты, цены и начатые чаты не меняются."
        onApplied={props.onApplied}
      />
    </>
  );
}

const SKILL_STATES: Readonly<Record<SkillState, string>> = {
  on: 'Включён',
  off: 'Выключен',
  unavailable: 'Убран для всех',
};

const SKILL_SOURCES: Readonly<Record<SharedSkill['source'], string>> = {
  owner: 'добавлен вами',
  built_in: 'встроенный',
  plugin: 'из плагина',
};

function SkillsEditor(
  props: EditorProps<'skills'> & { skills: readonly SharedSkill[] }
) {
  const [edits, setEdits] = createStore<Record<string, SkillState | undefined>>(
    {}
  );
  const stateOf = (id: string) => edits[id] ?? skillState(props.current, id);
  const choose = (id: string, value: string) => {
    const state = (Object.keys(SKILL_STATES) as SkillState[]).find(
      (name) => name === value
    );
    setEdits(
      produce((all) => {
        all[id] = state;
      })
    );
  };
  return (
    <>
      <ul class="owner-editor-list owner-offer-list">
        <For each={props.skills}>
          {(skill) => (
            <li>
              <div>
                {skill.title}
                <div class="owner-note">
                  {SKILL_SOURCES[skill.source]}. Сами включили:{' '}
                  {formatCount(skill.chose_on)}, выключили:{' '}
                  {formatCount(skill.chose_off)}
                </div>
              </div>
              <span class="owner-form">
                <select
                  aria-label={`Навык ${skill.title}`}
                  value={stateOf(skill.id)}
                  onChange={(event) =>
                    choose(skill.id, event.currentTarget.value)
                  }
                >
                  <For each={Object.entries(SKILL_STATES)}>
                    {([state, label]) => <option value={state}>{label}</option>}
                  </For>
                </select>
              </span>
            </li>
          )}
        </For>
      </ul>
      <DefaultsCommand
        draft={skillsDraft(props.current, edits)}
        reason={props.reason}
        consequences="«Включён» и «Выключен» действуют для тех, кто не переключал навык сам. «Убран для всех» скрывает навык и от тех, кто его включил, в том числе в начатых чатах. Личные и командные навыки не меняются."
        onApplied={props.onApplied}
      />
    </>
  );
}

function HomeEditor(props: EditorProps<'home'>) {
  const [widgets, setWidgets] = createSignal(
    props.current.value.widgets ?? undefined
  );
  return (
    <>
      <HomeLayoutEditor value={widgets()} onChange={setWidgets} />
      <div class="owner-row-actions">
        <button
          type="button"
          class="owner-btn"
          disabled={!widgets()}
          onClick={() => setWidgets(undefined)}
        >
          Вернуть встроенную
        </button>
      </div>
      <DefaultsCommand
        draft={homeDraft(props.current, widgets())}
        reason={props.reason}
        consequences="Такую «Главную» увидят те, кто не настраивал её сам и чья команда не задала общую. Чужие настройки не перезаписываются."
        onApplied={props.onApplied}
      />
    </>
  );
}

function ThemesSummary(props: { value: DefaultsAreas['themes']['value'] }) {
  const starting = (id: string | null | undefined) =>
    id ? themeName(id) : 'встроенная';
  const removed = () => props.value.unavailable?.length ?? 0;
  return (
    <>
      Светлая: {starting(props.value.light)}. Тёмная:{' '}
      {starting(props.value.dark)}. Убрано из выбора: {formatCount(removed())}
    </>
  );
}

function SkillsSummary(props: { page: DefaultsPage }) {
  const value = () => props.page.areas.skills.value;
  return (
    <>
      <Show
        when={props.page.skills}
        fallback={
          <OwnerUnknown
            label="Список не получен"
            note="Подсчёт не уложился в отведённое время"
          />
        }
      >
        {(skills) => <>Общих навыков: {formatCount(skills().length)}</>}
      </Show>
      . Выключено: {formatCount(value().off?.length ?? 0)}. Убрано:{' '}
      {formatCount(value().unavailable?.length ?? 0)}
    </>
  );
}

function DefaultsCards(props: {
  page: DefaultsPage;
  reason: OwnerReason;
  onApplied: () => void;
}) {
  const areas = () => props.page.areas;
  const applied = (close: () => void) => () => {
    close();
    props.onApplied();
  };
  const pluginNames = createMemo(
    () => new Map(bundledPlugins().map(({ id, name }) => [id, name]))
  );
  const homeWidgets = () =>
    areas()
      .home.value.widgets?.filter((widget) => widget.enabled)
      .map((widget) => widgetName(widget.id));
  return (
    <div class="owner-columns">
      <DefaultsCard
        title="Пространства в меню"
        scope="Для всех людей и команд"
        area={areas().spaces}
        summary={
          <NameList
            label="Скрыты"
            names={(areas().spaces.value.hidden ?? []).map(spaceName)}
            empty="Показаны все"
          />
        }
        editor={(close) => (
          <SpacesEditor
            current={areas().spaces}
            reason={props.reason}
            onApplied={applied(close)}
          />
        )}
      />
      <DefaultsCard
        title="Начальная «Главная»"
        scope="Для тех, у кого нет своей или командной"
        area={areas().home}
        summary={
          <Show when={homeWidgets()} fallback="Встроенная">
            {(names) => (
              <NameList label="Виджеты" names={names()} empty="Без виджетов" />
            )}
          </Show>
        }
        editor={(close) => (
          <HomeEditor
            current={areas().home}
            reason={props.reason}
            onApplied={applied(close)}
          />
        )}
      />
      <DefaultsCard
        title="Темы"
        scope="Начальная тема для тех, кто не выбрал свою. Набор тем для всех"
        area={areas().themes}
        summary={<ThemesSummary value={areas().themes.value} />}
        editor={(close) => (
          <ThemesEditor
            current={areas().themes}
            reason={props.reason}
            onApplied={applied(close)}
          />
        )}
      />
      <DefaultsCard
        title="Модель нового чата"
        scope="Для тех, кто ещё не выбирал модель"
        area={areas().models}
        summary={
          <Show when={areas().models.value.chat} fallback="Встроенная">
            {(id) => modelName(id())}
          </Show>
        }
        editor={(close) => (
          <ModelsEditor
            current={areas().models}
            reason={props.reason}
            onApplied={applied(close)}
          />
        )}
      />
      <DefaultsCard
        title="Плагины"
        scope="Доступность для всех. Устанавливает и включает каждый сам"
        area={areas().plugins}
        summary={
          <NameList
            label="Недоступны"
            names={(areas().plugins.value.unavailable ?? []).map(
              (id) => pluginNames().get(id) ?? id
            )}
            empty="Доступны все"
          />
        }
        editor={(close) => (
          <PluginsEditor
            current={areas().plugins}
            installs={props.page.plugins}
            reason={props.reason}
            onApplied={applied(close)}
          />
        )}
      />
      <DefaultsCard
        title="Навыки"
        scope="Общие навыки для всех. Личные и командные не затрагиваются"
        area={areas().skills}
        summary={<SkillsSummary page={props.page} />}
        editor={(close) => (
          <>
            <Show when={props.page.skills}>
              {(skills) => (
                <SkillsEditor
                  current={areas().skills}
                  skills={skills()}
                  reason={props.reason}
                  onApplied={applied(close)}
                />
              )}
            </Show>
            <PublishSkill
              revision={areas().skills.revision}
              reason={props.reason}
              onApplied={applied(close)}
            />
          </>
        )}
      />
    </div>
  );
}

/** What everyone is offered and starts with until they choose for themselves. */
export function Defaults() {
  const owner = useOwnerAdmin();
  const [reason, setReason] = createSignal<OwnerReason>('entitlement_change');
  const result = useOwnerQuery<DefaultsPage>(
    () => 'defaults',
    async (ctx) =>
      parseDefaults(
        await owner.client().readDomain(ctx, owner.csrf() ?? '', 'defaults', {})
      )
  );
  return (
    <section
      class="owner-section owner-stack"
      aria-label="Настройки по умолчанию"
    >
      <h2>Настройки по умолчанию</h2>
      <p class="owner-note">
        Что предлагается всем и с чего человек начинает. Личный выбор важнее
        начальных значений. Пока вы ничего не меняли, действует встроенное.
      </p>
      <div class="owner-form owner-form-grid">
        <ReasonSelect value={reason()} onChange={setReason} />
      </div>
      <Show when={result.loading()}>
        <OwnerLoading label="Загружаю настройки…" />
      </Show>
      <Show when={result.error()}>
        {(error) => <OwnerErrorView error={error()} onRetry={result.refetch} />}
      </Show>
      <Show when={result.data()}>
        {(page) => (
          <>
            <p class="owner-note">
              Данные на <OwnerTime value={page().generated_at} />
            </p>
            <DefaultsCards
              page={page()}
              reason={reason()}
              onApplied={result.refetch}
            />
          </>
        )}
      </Show>
    </section>
  );
}
