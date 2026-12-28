import IconSearch from '@phosphor/magnifying-glass.svg';
import { A, useLocation, useNavigate, useParams } from '@solidjs/router';
import {
  createEffect,
  createMemo,
  createRenderEffect,
  createSignal,
  For,
  on,
  Show,
  untrack,
} from 'solid-js';
import { setPageSeo } from '../../../app/utils/utilSeo';
import '../../marketing/components/light-page.css';
import {
  accessSummary,
  type Catalog,
  type CatalogFilter,
  type CatalogPackage,
  countPackages,
  formatUpdated,
  GROUPS,
  type GroupId,
  groupById,
  matchPackages,
  PACKAGE_TYPES,
  PLATFORMS,
  packagePath,
  packageSlug,
  parseFilter,
  REACHES,
  sortedPermissions,
} from '../core/catalog';
import published from '../data/catalog.json';
import './plugins.css';

const { packages, icons } = published as Catalog;

const LIST_PATH = '/plugins';
const NOTE =
  'Каталог готовится: часть пакетов может ещё не работать в приложении.';
const APP_URL = 'https://app.rox.one/';
const GROUP_CHOICES: { id?: GroupId; title: string }[] = [
  { title: 'Все' },
  ...GROUPS,
];

function PackageIcon(props: { name: string }) {
  return (
    <span class="plugins-icon" aria-hidden="true">
      <svg viewBox="0 0 256 256" fill="currentColor">
        <path d={icons[props.name]} />
      </svg>
    </span>
  );
}

function Cards(props: { packages: CatalogPackage[]; onOpen?: () => void }) {
  return (
    <ul class="plugins-cards">
      <For each={props.packages}>
        {(item) => (
          <li>
            <A href={packagePath(item)} onClick={() => props.onOpen?.()}>
              <PackageIcon name={item.icon} />
              <h3>{item.name}</h3>
              <p>{item.summary}</p>
              <small>{accessSummary(item)}</small>
            </A>
          </li>
        )}
      </For>
    </ul>
  );
}

/** One mark per package, as tall as the number of permissions it asks for. */
function Ticks(props: {
  shown: Set<CatalogPackage>;
  onOpen: (item: CatalogPackage) => void;
}) {
  const [pointed, setPointed] = createSignal<CatalogPackage>();
  const narrowed = () => props.shown.size < packages.length;
  return (
    <>
      {/* A picture of the list below, which has the same links for keyboards
          and screen readers. */}
      <div
        class="plugins-ticks"
        aria-hidden="true"
        onPointerLeave={() => setPointed(undefined)}
      >
        <For each={packages}>
          {(item) => (
            <i
              classList={{
                'is-on': narrowed() && props.shown.has(item),
                'is-off': !props.shown.has(item),
              }}
              style={{
                height: `${24 + (item.group === 'bots' ? 6 : Math.min(item.permissions.length, 6)) * 12.5}%`,
              }}
              onPointerEnter={() => setPointed(item)}
              onClick={() => props.onOpen(item)}
            />
          )}
        </For>
      </div>
      <p class="plugins-key">
        <span>
          Штрих обозначает пакет. Чем он выше, тем больше доступов просит. Боты
          стоят слева и самые высокие: они работают с вашими доступами.
        </span>
        <b aria-hidden="true">
          <Show when={pointed()}>
            {(item) => `${item().name}. ${accessSummary(item())}`}
          </Show>
        </b>
      </p>
    </>
  );
}

function PackageList(props: { onOpen: () => void }) {
  const location = useLocation();
  const navigate = useNavigate();
  const filter = createMemo(() => parseFilter(location.search));
  const matching = createMemo(() => matchPackages(packages, filter()));
  const visible = createMemo(() => {
    const { group } = filter();
    return group
      ? matching().filter((item) => item.group === group)
      : matching();
  });
  const shown = createMemo(() => new Set(visible()));
  const groupCount = (id?: GroupId) =>
    id
      ? matching().filter((item) => item.group === id).length
      : matching().length;
  let search!: HTMLInputElement;

  const apply = (change: Partial<CatalogFilter>) => {
    const next = { ...filter(), ...change };
    const params = new URLSearchParams();
    if (next.query.trim()) params.set('q', next.query.trim());
    if (next.group) params.set('group', next.group);
    if (next.type) params.set('type', next.type);
    if (next.platform) params.set('platform', next.platform);
    if (next.free) params.set('free', '1');
    const query = params.toString();
    navigate(query ? `${LIST_PATH}?${query}` : LIST_PATH, {
      replace: true,
      scroll: false,
    });
  };

  // The address follows the field, never the other way while someone types.
  createEffect(() => {
    const { query } = filter();
    if (document.activeElement !== search) search.value = query;
  });

  const reset = () => {
    search.value = '';
    navigate(LIST_PATH, { replace: true, scroll: false });
    // The button disappears with the message.
    search.focus();
  };

  return (
    <>
      <header class="plugins-hero">
        <h1>Что можно добавить в Rox</h1>
        <p>
          Расширения и боты для почты, документов, задач и кода. У каждого
          заранее видно, к чему он получит доступ.
        </p>
        <p class="plugins-note">{NOTE}</p>
        <div class="plugins-search">
          <IconSearch aria-hidden="true" />
          <input
            ref={search}
            type="search"
            autocomplete="off"
            aria-label="Поиск по каталогу"
            placeholder="Например, письма или GitHub"
            value={untrack(() => filter().query)}
            onInput={(event) => apply({ query: event.currentTarget.value })}
          />
        </div>
        <Ticks
          shown={shown()}
          onOpen={(item) => {
            props.onOpen();
            navigate(packagePath(item));
          }}
        />
      </header>

      <div class="plugins-body">
        <nav class="plugins-groups" aria-label="Группы">
          <For each={GROUP_CHOICES}>
            {(group) => (
              <button
                type="button"
                aria-pressed={filter().group === group.id}
                onClick={() => apply({ group: group.id })}
              >
                {group.title}
                <span>{groupCount(group.id)}</span>
              </button>
            )}
          </For>
        </nav>

        <div>
          <div class="plugins-tools" role="group" aria-label="Фильтры">
            <select
              class="plugins-group-select"
              aria-label="Группа"
              onChange={(event) =>
                apply({
                  group: GROUPS.find(
                    ({ id }) => id === event.currentTarget.value
                  )?.id,
                })
              }
            >
              <For each={GROUP_CHOICES}>
                {(group) => (
                  <option
                    value={group.id ?? ''}
                    selected={filter().group === group.id}
                  >
                    {group.id ? group.title : 'Все группы'} (
                    {groupCount(group.id)})
                  </option>
                )}
              </For>
            </select>
            <select
              aria-label="Тип"
              onChange={(event) =>
                apply({
                  type:
                    (event.currentTarget.value as CatalogFilter['type']) ||
                    undefined,
                })
              }
            >
              <option value="">Любой тип</option>
              <For each={Object.entries(PACKAGE_TYPES)}>
                {([value, title]) => (
                  <option value={value} selected={filter().type === value}>
                    {title}
                  </option>
                )}
              </For>
            </select>
            <select
              aria-label="Где работает"
              onChange={(event) =>
                apply({
                  platform:
                    (event.currentTarget.value as CatalogFilter['platform']) ||
                    undefined,
                })
              }
            >
              <option value="">Платформа</option>
              <For each={Object.entries(PLATFORMS)}>
                {([value, title]) => (
                  <option value={value} selected={filter().platform === value}>
                    {title}
                  </option>
                )}
              </For>
            </select>
            <label>
              <input
                type="checkbox"
                checked={filter().free}
                onChange={(event) =>
                  apply({ free: event.currentTarget.checked })
                }
              />
              Без доступов
            </label>
            <output aria-live="polite">
              {countPackages(visible().length)}
            </output>
          </div>

          <Show
            when={visible().length > 0}
            fallback={
              <section class="plugins-empty">
                <h2>Ничего не нашлось</h2>
                <p>
                  {matching().length > 0
                    ? `В других группах есть ${countPackages(matching().length)}.`
                    : 'Попробуйте другое слово или снимите фильтры.'}
                </p>
                <button type="button" class="plugins-pill" onClick={reset}>
                  Показать весь каталог
                </button>
              </section>
            }
          >
            <For
              each={GROUPS.filter(({ id }) =>
                visible().some((item) => item.group === id)
              )}
            >
              {(group) => {
                const items = createMemo(() =>
                  visible().filter((item) => item.group === group.id)
                );
                return (
                  <section class="plugins-group">
                    <header>
                      <h2>{group.title}</h2>
                      <span>{items().length}</span>
                    </header>
                    <p>{group.text}</p>
                    <Cards packages={items()} onOpen={props.onOpen} />
                  </section>
                );
              }}
            </For>
          </Show>
        </div>
      </div>
    </>
  );
}

function PackageDetails(props: { item: CatalogPackage; listPath: string }) {
  const group = () => groupById(props.item.group);
  const nearby = () =>
    packages
      .filter((item) => item.group === props.item.group && item !== props.item)
      .slice(0, 3);
  return (
    <article class="plugins-package">
      <A href={props.listPath} class="plugins-back">
        ← Каталог
      </A>
      <header>
        <PackageIcon name={props.item.icon} />
        <div>
          <h1 tabindex="-1">{props.item.name}</h1>
          <p>{props.item.summary}</p>
        </div>
        <a class="plugins-pill is-dark" href={APP_URL}>
          Открыть Rox
        </a>
      </header>
      <p class="plugins-note">{NOTE}</p>

      <div class="plugins-columns">
        <div>
          <section class="plugins-box">
            <h2>Что делает</h2>
            <p>{props.item.description}</p>
          </section>
          <section class="plugins-box">
            <h2>К чему получит доступ</h2>
            <Show
              when={props.item.permissions.length > 0}
              fallback={
                <Show
                  when={props.item.group === 'bots'}
                  fallback={<p>Пакет не запрашивает доступов.</p>}
                >
                  <p>
                    Бот может читать то, что видите вы в Rox, и обращаться к
                    сервисам, которые вы подключили. Новый бот отвечает во всех
                    ваших каналах. Каналы, сервисы и то, что бот делает сам,
                    настраиваются в его профиле.
                  </p>
                  <Show when={props.item.services}>
                    {(services) => (
                      <p>Рассчитан на сервис {services().join(', ')}.</p>
                    )}
                  </Show>
                </Show>
              }
            >
              <ul>
                <For each={sortedPermissions(props.item)}>
                  {(permission) => (
                    <li>
                      <span
                        classList={{ 'is-acting': permission.reach !== 'read' }}
                      >
                        {REACHES[permission.reach]}
                      </span>
                      {permission.text}
                    </li>
                  )}
                </For>
              </ul>
            </Show>
          </section>
        </div>
        <aside class="plugins-box" aria-label="О пакете">
          <dl>
            <div>
              <dt>Версия</dt>
              <dd>{props.item.version}</dd>
            </div>
            <div>
              <dt>Обновлено</dt>
              <dd>{formatUpdated(props.item.updated)}</dd>
            </div>
            <div>
              <dt>Где работает</dt>
              <dd>
                {props.item.platforms
                  .map((platform) => PLATFORMS[platform])
                  .join(', ')}
              </dd>
            </div>
            <div>
              <dt>Автор</dt>
              <dd>{props.item.author}</dd>
            </div>
            <Show when={props.item.basedOn}>
              {(repository) => (
                <div>
                  <dt>Основан на</dt>
                  <dd>
                    <a href={repository()} rel="noopener">
                      {new URL(repository()).pathname.slice(1)}
                    </a>
                  </dd>
                </div>
              )}
            </Show>
            <div>
              <dt>Лицензия</dt>
              <dd>{props.item.license}</dd>
            </div>
            <div>
              <dt>Код пакета</dt>
              <dd>{props.item.id}</dd>
            </div>
          </dl>
        </aside>
      </div>

      <section class="plugins-nearby">
        <h2>Рядом в группе «{group().title}»</h2>
        <Cards packages={nearby()} />
      </section>
    </article>
  );
}

const scrollRoot = () => document.getElementById('app-scroll-root');

/** Serves both `/plugins` and `/plugins/:package`. */
export default function PluginsPage() {
  const params = useParams();
  const location = useLocation();
  const item = createMemo(() =>
    packages.find(({ id }) => packageSlug(id) === params.package)
  );

  // Where the reader left the list, for the way back from a package.
  let listPath = LIST_PATH;
  let listScroll = 0;
  const leaveList = () => {
    listPath = `${LIST_PATH}${location.search}`;
    listScroll = scrollRoot()?.scrollTop ?? 0;
  };

  createRenderEffect(() => {
    const current = item();
    // Not in search results until the list is limited to packages that are
    // known to work in the released app.
    const noindex = true;
    if (current)
      setPageSeo({
        title: `${current.name} · Расширения Rox`,
        description: current.summary,
        path: packagePath(current),
        lang: 'ru',
        noindex,
      });
    else
      setPageSeo({
        title: params.package
          ? 'Пакет не найден · Rox'
          : 'Расширения и боты · Rox',
        description:
          'Расширения и боты для почты, документов, задач и кода. У каждого видно, к чему он получит доступ.',
        path: LIST_PATH,
        lang: 'ru',
        noindex,
      });
  });

  let page!: HTMLDivElement;
  createEffect(
    on(
      () => params.package,
      (slug, previous) => {
        const back = !slug && `${LIST_PATH}${location.search}` === listPath;
        const settle = () => {
          if (slug) page.querySelector('h1')?.focus({ preventScroll: true });
          else if (back) {
            page
              .querySelector<HTMLElement>(
                `.plugins-cards a[href$="/${previous}"]`
              )
              ?.focus({ preventScroll: true });
            scrollRoot()?.scrollTo({ top: listScroll });
          }
        };
        // The site scrolls every new page to its top in the next frame, so the
        // place in the list is set again after that.
        requestAnimationFrame(() => {
          settle();
          requestAnimationFrame(settle);
        });
      },
      { defer: true }
    )
  );

  return (
    <div class="light-page plugins" lang="ru" ref={page}>
      <Show when={params.package} fallback={<PackageList onOpen={leaveList} />}>
        <Show
          when={item()}
          fallback={
            <section class="plugins-empty">
              <h1 tabindex="-1">Такого пакета нет</h1>
              <p>Возможно, его убрали из каталога или в адресе опечатка.</p>
              <A class="plugins-pill" href={LIST_PATH}>
                Показать весь каталог
              </A>
            </section>
          }
        >
          {(current) => <PackageDetails item={current()} listPath={listPath} />}
        </Show>
      </Show>
      <footer>
        <p>Каталог собирается из подписанного списка пакетов Rox.</p>
        <A href="/directory">Rox Directory</A>
        <A href="/sdk">SDK и API для разработчиков</A>
        <a href="https://github.com/rox-one/rox">GitHub</a>
      </footer>
    </div>
  );
}
