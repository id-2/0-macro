import { For } from 'solid-js';
import { SiteIcon } from '../../marketing/components/SiteIcon';
import { OPEN } from '../../marketing/core/availability';
import { GITHUB_URL, type SiteIconName } from '../../marketing/core/site-links';
import { findPage } from '../core/sections';
import { DocsSections } from './DocsSections';
import { SiteSearch } from './SiteSearch';

const QUICK_LINKS: readonly { title: string; href: string }[] = [
  { title: 'Подключить почту', href: '/docs/product/email' },
  { title: 'Роли в команде', href: '/docs/account/teams' },
  { title: 'Кто видит документ', href: '/docs/product/sharing' },
  OPEN.mcp
    ? { title: 'Подключить Claude', href: '/docs/AI/mcp/overview' }
    : { title: 'Подключить GitHub', href: '/docs/integrations/github' },
];

const FIRST_STEPS: readonly {
  slug: string;
  icon: SiteIconName;
  text: string;
}[] = [
  {
    slug: 'switch-to-macro',
    icon: 'start',
    text: 'Перенести почту, задачи и файлы',
  },
  {
    slug: 'product/agents',
    icon: 'agent',
    text: 'Поручить работу и проверить результат',
  },
  {
    slug: 'product/email',
    icon: 'mail',
    text: 'Подключить ящик и разобрать входящие',
  },
  {
    slug: 'product/sharing',
    icon: 'lock',
    text: 'Кто и что увидит, когда вы делитесь',
  },
  {
    slug: 'account/teams',
    icon: 'team',
    text: 'Пригласить людей и выбрать роли',
  },
  OPEN.mcp
    ? {
        slug: 'AI/mcp/overview',
        icon: 'connect',
        text: 'Дать своему ИИ доступ к Rox',
      }
    : {
        slug: 'AI/cursor',
        icon: 'connect',
        text: 'Поручать код агентам Cursor из Rox',
      },
];

/** The start page of the documentation: a question first, sections beside it. */
export function DocsHome() {
  return (
    <main class="docs-home">
      <div class="docs-home-ask">
        <h1>Что хотите сделать?</h1>
        <SiteSearch
          label="Поиск по документации"
          placeholder="Например, как пригласить команду"
        />
        <ul class="docs-home-links">
          <For each={QUICK_LINKS}>
            {(link) => (
              <li>
                <a href={link.href}>{link.title}</a>
              </li>
            )}
          </For>
        </ul>
      </div>
      <section>
        <h2>С чего начать</h2>
        <div class="docs-home-steps">
          <For each={FIRST_STEPS}>
            {(step) => (
              <a href={findPage(step.slug)?.href}>
                <SiteIcon name={step.icon} size={24} />
                <span>
                  <strong>{findPage(step.slug)?.navTitle}</strong>
                  {step.text}
                </span>
              </a>
            )}
          </For>
        </div>
      </section>
      <section class="docs-home-sections">
        <h2>Все разделы</h2>
        <DocsSections counts />
      </section>
      <section>
        <h2>Не нашли ответ</h2>
        <div class="docs-home-help">
          <a href="mailto:support@rox.one">
            <SiteIcon name="chat" size={22} />
            <span>
              <strong>Написать в поддержку</strong>
              support@rox.one
            </span>
          </a>
          <a href={`${GITHUB_URL}/issues`} target="_blank" rel="noreferrer">
            <SiteIcon name="code" size={22} />
            <span>
              <strong>Сообщить об ошибке</strong>В открытом репозитории на
              GitHub
            </span>
          </a>
        </div>
      </section>
    </main>
  );
}
