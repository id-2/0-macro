import ArrowRight from '@icon/system/regular/arrow-right.svg';
import Check from '@icon/system/regular/check.svg';
import { createSignal, For, type JSX, Show } from 'solid-js';
import {
  handleDemoClick,
  handleSignupLinkClick,
} from '../../../app/utils/utilCta';
import { setPageSeo } from '../../../app/utils/utilSeo';
import {
  type Changelog,
  formatDay,
  releaseAnchor,
  releaseHeading,
} from '../../changelog/core/changelog';
import changelog from '../../changelog/data/changelog.json';
import {
  AgentFragment,
  CallFragment,
  DocumentFragment,
  LinkedObjects,
  MailFragment,
  TaskFragment,
} from '../components/home/HomeFragments';
import { SiteIcon } from '../components/SiteIcon';
import { OPEN } from '../core/availability';
import { DEMO_REQUEST_PATH } from '../core/navigation';
import { PLAN_PRICES, PRO_TRIAL_DAYS } from '../core/plan-catalog';
import {
  CHANGELOG_PATH,
  GITHUB_URL,
  SIGNUP_PATH,
  type SiteIconName,
} from '../core/site-links';
import './home-page.css';

const TILES: readonly {
  icon: SiteIconName;
  title: string;
  description: string;
  href: string;
  fragment: () => JSX.Element;
}[] = [
  {
    icon: 'agent',
    title: 'Агенты',
    description: 'Делают работу и показывают, что сделали',
    href: '/agents',
    fragment: AgentFragment,
  },
  {
    icon: 'mail',
    title: 'Почта',
    description: 'Все ящики в одном окне',
    href: '/email',
    fragment: MailFragment,
  },
  {
    icon: 'task',
    title: 'Задачи',
    description: 'Для людей и агентов',
    href: '/tasks',
    fragment: TaskFragment,
  },
  {
    icon: 'call',
    title: 'Звонки',
    description: 'Запись и расшифровка',
    href: '/calls',
    fragment: CallFragment,
  },
  {
    icon: 'doc',
    title: 'Документы',
    description: 'Ссылаются на всё остальное',
    href: '/documents',
    fragment: DocumentFragment,
  },
];

const MORE: readonly { icon: SiteIconName; title: string; href: string }[] = [
  { icon: 'chat', title: 'Чаты', href: '/channels' },
  { icon: 'calendar', title: 'Календарь', href: '/calendar' },
  { icon: 'crm', title: 'CRM', href: '/crm' },
  { icon: 'database', title: 'Базы данных', href: '/databases' },
  { icon: 'table', title: 'Таблицы', href: '/spreadsheets' },
  { icon: 'form', title: 'Формы', href: '/forms' },
  { icon: 'drive', title: 'Диск', href: '/drive' },
  { icon: 'canvas', title: 'Доски', href: '/canvas' },
  { icon: 'routine', title: 'Рутины', href: '/routines' },
];

const POINTS: readonly {
  icon: SiteIconName;
  title: string;
  text: string;
}[] = [
  {
    icon: 'link',
    title: 'Упоминания связывают',
    text: 'Напишите @ и сошлитесь на задачу, письмо или запись CRM.',
  },
  {
    icon: 'lock',
    title: 'Доступ следует за ссылкой',
    text: 'Поделились в канале, и его участники смогут открыть.',
  },
  {
    icon: 'search',
    title: 'Один поиск на всё',
    text: 'Письма, файлы, задачи и звонки, к которым у вас есть доступ.',
  },
];

const NEWS_COUNT = 3;

function StartLink(props: { event: string }) {
  return (
    <a
      class="rx-button rx-button-big"
      href={SIGNUP_PATH}
      target="_self"
      data-cta={props.event}
      onClick={(event) => handleSignupLinkClick(event, SIGNUP_PATH)}
    >
      Начать бесплатно
    </a>
  );
}

function DemoLink(props: { event: string }) {
  return (
    <a
      class="rx-button rx-button-big rx-button-line"
      href={DEMO_REQUEST_PATH}
      target="_blank"
      rel="noopener noreferrer"
      onClick={() => handleDemoClick(props.event)}
    >
      Запросить демо
    </a>
  );
}

function CodePanel() {
  const [tab, setTab] = createSignal<'sdk' | 'mcp'>('sdk');
  const Key = (props: { children: JSX.Element }) => (
    <span class="rx-code-key">{props.children}</span>
  );
  const Text = (props: { children: JSX.Element }) => (
    <span class="rx-code-text">{props.children}</span>
  );
  const Note = (props: { children: JSX.Element }) => (
    <span class="rx-code-note">{props.children}</span>
  );
  return (
    <div class="rx-code">
      <Show when={OPEN.mcp}>
        <fieldset class="rx-code-tabs">
          <legend class="rx-sr-only">Пример кода</legend>
          <button
            type="button"
            aria-pressed={tab() === 'sdk'}
            onClick={() => setTab('sdk')}
          >
            SDK
          </button>
          <button
            type="button"
            aria-pressed={tab() === 'mcp'}
            onClick={() => setTab('mcp')}
          >
            MCP
          </button>
        </fieldset>
      </Show>
      {/* Both samples take the same grid cell, so switching never moves the page. */}
      <div class="rx-code-samples">
        <pre data-shown={tab() === 'sdk'}>
          <code>
            <Key>import</Key>
            {' { Rox } '}
            <Key>from</Key> <Text>'@rox-one/sdk'</Text>
            {';\n\n'}
            <Note>// ключ берётся из ROX_API_KEY</Note>
            {'\n'}
            <Key>const</Key>
            {' rox = '}
            <Key>new</Key>
            {' Rox({});\n\n'}
            <Key>for await</Key>
            {' ('}
            <Key>const</Key>
            {' hit '}
            <Key>of</Key>
            {'\n  rox.documents.search('}
            <Text>'договор'</Text>
            {')) {\n  console.log(hit);\n}'}
          </code>
        </pre>
        <Show when={OPEN.mcp}>
          <pre data-shown={tab() === 'mcp'}>
            <code>
              <Note># Claude Code</Note>
              {'\nclaude mcp add \\\n  --transport http rox \\\n  '}
              <Text>https://mcp-server.rox.one/mcp</Text>
              {'\n\n'}
              <Note># Codex CLI</Note>
              {'\ncodex mcp add rox \\\n  --url '}
              <Text>https://mcp-server.rox.one/mcp</Text>
            </code>
          </pre>
        </Show>
      </div>
    </div>
  );
}

function StartCard(props: {
  title: string;
  description: string;
  price: string;
  points: readonly string[];
  action: JSX.Element;
}) {
  return (
    <article class="rx-start-card">
      <div>
        <h3>{props.title}</h3>
        <p>{props.description}</p>
      </div>
      <p class="rx-start-price">{props.price}</p>
      <ul>
        <For each={props.points}>
          {(point) => (
            <li>
              <Check width="20" height="20" aria-hidden="true" />
              {point}
            </li>
          )}
        </For>
      </ul>
      <div class="rx-start-action">{props.action}</div>
    </article>
  );
}

/** The home page of the website. It is static, so it paints from the HTML. */
export function HomePage() {
  setPageSeo({
    title: 'Rox: одно рабочее место для людей и агентов',
    description:
      'Почта, чаты, задачи, документы, звонки и CRM связаны между собой. Агенты видят тот же контекст, что и команда. Исходный код открыт.',
    path: '/',
    lang: 'ru',
  });
  const news = (changelog as Changelog).releases
    .filter((release) => release.entries.length > 0)
    .slice(0, NEWS_COUNT);
  return (
    <main class="rx rx-home" lang="ru">
      <section class="rx-section rx-hero">
        <h1>
          Одно рабочее место для людей <span>и агентов</span>
        </h1>
        <p>
          Rox связывает людей, агентов и материалы в одном проекте: от поручения
          до результата, который можно проверить.
        </p>
        <div class="rx-hero-actions">
          <StartLink event="hero" />
          <DemoLink event="hero_book_demo" />
        </div>
        <small>Есть бесплатный тариф. Работает в браузере.</small>
      </section>

      <section class="rx-section" aria-labelledby="rx-inside">
        <h2 id="rx-inside" class="rx-sr-only">
          Что внутри Rox
        </h2>
        <div class="rx-bento">
          <For each={TILES}>
            {(tile) => (
              <article class="rx-tile" data-kind={tile.icon}>
                {tile.fragment()}
                <div class="rx-tile-foot">
                  <div>
                    <h3>
                      <SiteIcon name={tile.icon} />
                      <a href={tile.href}>{tile.title}</a>
                    </h3>
                    <p>{tile.description}</p>
                  </div>
                  <span class="rx-tile-arrow" aria-hidden="true">
                    <ArrowRight width="18" height="18" />
                  </span>
                </div>
              </article>
            )}
          </For>
        </div>
        <nav class="rx-more" aria-label="Остальные продукты">
          <For each={MORE}>
            {(item) => (
              <a href={item.href}>
                <SiteIcon name={item.icon} size={18} />
                {item.title}
              </a>
            )}
          </For>
        </nav>
      </section>

      <section
        class="rx-section rx-graph rx-spaced"
        aria-labelledby="rx-linked"
      >
        <div class="rx-graph-text">
          <h2 id="rx-linked">
            Письмо, задача, звонок и документ знают друг о друге
          </h2>
          <For each={POINTS}>
            {(point) => (
              <div class="rx-point">
                <SiteIcon name={point.icon} size={22} />
                <div>
                  <h3>{point.title}</h3>
                  <p>{point.text}</p>
                </div>
              </div>
            )}
          </For>
        </div>
        <LinkedObjects />
      </section>

      <section class="rx-section" aria-labelledby="rx-open">
        <div class="rx-dev">
          <div class="rx-dev-text">
            <h2 id="rx-open">Код открыт. Стройте на нём</h2>
            <p>
              Rox распространяется по лицензии AGPL-3.0.{' '}
              {OPEN.mcp
                ? 'Подключите своего агента по MCP или пишите на TypeScript SDK.'
                : 'Пишите свои сценарии и приложения на TypeScript SDK.'}
            </p>
            <div class="rx-dev-actions">
              <a
                class="rx-button rx-button-on-dark"
                href={GITHUB_URL}
                target="_blank"
                rel="noopener noreferrer"
              >
                Открыть GitHub
              </a>
              <a class="rx-button rx-button-ghost" href="/sdk">
                Подробнее об SDK
              </a>
            </div>
          </div>
          <CodePanel />
        </div>
      </section>

      <Show when={news.length > 0}>
        <section
          class="rx-section rx-news rx-spaced-top"
          aria-labelledby="rx-news"
        >
          <div>
            <h2 id="rx-news">Что нового</h2>
            <a class="rx-button rx-button-line" href={CHANGELOG_PATH}>
              Все изменения
            </a>
          </div>
          <ul>
            <For each={news}>
              {(release) => (
                <li>
                  <a href={`${CHANGELOG_PATH}#${releaseAnchor(release)}`}>
                    <time dateTime={release.date}>
                      {formatDay(release.date)}
                    </time>
                    <span>{releaseHeading(release)}</span>
                  </a>
                </li>
              )}
            </For>
          </ul>
        </section>
      </Show>

      <section class="rx-section rx-spaced" aria-labelledby="rx-begin">
        <h2 id="rx-begin">Как начать</h2>
        <div class="rx-start">
          <StartCard
            title="Начните сами"
            description="Для себя и небольшой команды"
            price={`Бесплатно. Pro: ${PLAN_PRICES.pro.monthly} за место в месяц, первые ${PRO_TRIAL_DAYS} дней бесплатно`}
            points={[
              'Почта, чаты, задачи и документы в одном аккаунте',
              'Два почтовых ящика на бесплатном тарифе, на Pro без ограничений',
              'Звонки с записью и расшифровкой на Pro',
            ]}
            action={<StartLink event="closing" />}
          />
          <StartCard
            title="Для компании"
            description="Покажем Rox и ответим на вопросы о безопасности"
            price={`Business: ${PLAN_PRICES.business.annual} за место в месяц при оплате за год, ${PLAN_PRICES.business.monthly} помесячно`}
            points={[
              'Вход через SSO и SAML',
              'Соглашение об обработке данных',
              'Приоритетная поддержка',
            ]}
            action={<DemoLink event="closing_book_demo" />}
          />
        </div>
      </section>
    </main>
  );
}
