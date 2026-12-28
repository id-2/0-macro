import CaretDown from '@icon/system/regular/caret-down.svg';
import List from '@icon/system/regular/list.svg';
import SearchIcon from '@icon/system/regular/magnifying-glass.svg';
import Close from '@icon/system/regular/x.svg';
import {
  createEffect,
  createSignal,
  createUniqueId,
  For,
  lazy,
  on,
  onCleanup,
  onMount,
  type ParentProps,
  Show,
  Suspense,
} from 'solid-js';
import { handleSignupLinkClick } from '../../../app/utils/utilCta';
import {
  LOGIN_PATH,
  MAIN_LINKS,
  PRODUCT_GROUPS,
  RESOURCE_LINKS,
  SIGNUP_PATH,
} from '../core/site-links';
import { preloadTutorialPreview } from '../primitives/preloadTutorialPreview';
import { DemoBookingDialog } from './DemoBookingDialog';
import { SiteIcon } from './SiteIcon';
import { SiteLogo } from './SiteLogo';
import './site-header.css';

const SiteSearchDialog = lazy(
  () => import('../../documentation/components/SiteSearchDialog')
);

type Menu = 'products' | 'resources';

/** Pointing at or focusing a page link fetches that page's hero frame early. */
function preloadLinkedPage(event: Event) {
  if (!(event.target instanceof Element)) return;
  const link = event.target.closest('a');
  if (link) preloadTutorialPreview(new URL(link.href).pathname);
}

/** The website's one header. Below 1080px its menu opens over the whole page. */
/** An entry of the menus that has no address yet. */
function SoonLabel(props: { title: string; description?: string }) {
  return (
    <span>
      <span class="rx-menu-soon">
        {props.title}
        <span class="rx-soon">Скоро</span>
      </span>
      <small>{props.description}</small>
    </span>
  );
}

export function SiteHeader(props: {
  currentPath?: string;
  /** Draws the line under the header once the page is scrolled beneath it. */
  scrolled?: boolean;
}) {
  let header!: HTMLElement;
  let burger!: HTMLButtonElement;
  const navigationId = createUniqueId();
  const [menu, setMenu] = createSignal<Menu>();
  const [phoneOpen, setPhoneOpen] = createSignal(false);
  const [searching, setSearching] = createSignal(false);
  const closeAll = () => {
    setMenu(undefined);
    setPhoneOpen(false);
  };
  const isCurrent = (href: string) => {
    const path = props.currentPath?.replace(/\/$/, '');
    return path === href || path?.startsWith(`${href}/`) ? 'page' : undefined;
  };
  createEffect(on(() => props.currentPath, closeAll, { defer: true }));

  onMount(() => {
    const shortcut = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.altKey || event.shiftKey) return;
      if (!(event.metaKey || event.ctrlKey)) return;
      if (event.code !== 'KeyK') return;
      event.preventDefault();
      // A page can have opened the same search from a button of its own.
      if (document.querySelector('.rx-search-dialog')) return;
      closeAll();
      setSearching(true);
    };
    const outside = (event: PointerEvent) => {
      if (event.target instanceof Node && !header.contains(event.target))
        closeAll();
    };
    // The open phone menu would stay on top of the page at a desktop width.
    const wide = window.matchMedia('(min-width: 1080px)');
    wide.addEventListener('change', closeAll);
    window.addEventListener('keydown', shortcut);
    document.addEventListener('pointerdown', outside);
    onCleanup(() => {
      wide.removeEventListener('change', closeAll);
      window.removeEventListener('keydown', shortcut);
      document.removeEventListener('pointerdown', outside);
    });
  });

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape' && (menu() || phoneOpen())) {
      event.preventDefault();
      const open = menu();
      if (open) {
        setMenu(undefined);
        header
          .querySelector<HTMLElement>(`[data-menu-trigger='${open}']`)
          ?.focus();
      } else {
        setPhoneOpen(false);
        burger.focus();
      }
      return;
    }
    if (event.key !== 'Tab' || !phoneOpen()) return;
    const focusable = Array.from(
      header.querySelectorAll<HTMLElement>('a, button')
    ).filter((node) => node.getClientRects().length > 0);
    const edge = event.shiftKey ? focusable[0] : focusable.at(-1);
    if (document.activeElement !== edge) return;
    event.preventDefault();
    (event.shiftKey ? focusable.at(-1) : focusable[0])?.focus();
  };

  function MenuSection(section: ParentProps<{ id: Menu; title: string }>) {
    const panelId = createUniqueId();
    const open = () => menu() === section.id;
    return (
      <div class="rx-menu">
        <button
          type="button"
          class="rx-nav-item"
          data-menu-trigger={section.id}
          aria-expanded={open()}
          aria-controls={panelId}
          onClick={() => setMenu(open() ? undefined : section.id)}
        >
          {section.title}
          <CaretDown width="14" height="14" aria-hidden="true" />
        </button>
        {/* Hidden, not absent, so a crawler still finds every page link. */}
        <div
          id={panelId}
          class={`rx-menu-panel rx-menu-${section.id}`}
          hidden={!open()}
        >
          {section.children}
        </div>
      </div>
    );
  }

  return (
    <header
      ref={header}
      class="rx rx-header"
      lang="ru"
      data-open={phoneOpen()}
      data-scrolled={props.scrolled || undefined}
      onKeyDown={onKeyDown}
      onFocusOut={(event) => {
        const next = event.relatedTarget;
        if (next instanceof Node && !header.contains(next)) closeAll();
      }}
    >
      <div class="rx-header-bar">
        <SiteLogo />
        <nav
          id={navigationId}
          class="rx-nav"
          aria-label="Основная навигация"
          onPointerOver={preloadLinkedPage}
          onFocusIn={preloadLinkedPage}
          onClick={(event) => {
            if (event.target instanceof Element && event.target.closest('a'))
              closeAll();
          }}
        >
          <MenuSection id="products" title="Продукт">
            <For each={PRODUCT_GROUPS}>
              {(group) => (
                <div>
                  <p class="rx-menu-heading">{group.title}</p>
                  <For each={group.items}>
                    {(item) => (
                      <Show
                        when={item.href}
                        fallback={
                          <div class="rx-menu-link">
                            <SiteIcon name={item.icon} />
                            <SoonLabel {...item} />
                          </div>
                        }
                      >
                        {(href) => (
                          <a
                            class="rx-menu-link"
                            href={href()}
                            aria-current={isCurrent(href())}
                          >
                            <SiteIcon name={item.icon} />
                            <span>
                              {item.title}
                              <small>{item.description}</small>
                            </span>
                          </a>
                        )}
                      </Show>
                    )}
                  </For>
                </div>
              )}
            </For>
          </MenuSection>
          <For each={MAIN_LINKS}>
            {(link) => (
              <a
                class="rx-nav-item"
                href={link.href}
                aria-current={isCurrent(link.href)}
              >
                {link.title}
              </a>
            )}
          </For>
          <MenuSection id="resources" title="Ресурсы">
            <For each={RESOURCE_LINKS}>
              {(link) => (
                <Show
                  when={link.href}
                  fallback={
                    <div class="rx-menu-link">
                      <SoonLabel {...link} />
                    </div>
                  }
                >
                  {(href) => (
                    <a
                      class="rx-menu-link"
                      href={href()}
                      aria-current={isCurrent(href())}
                    >
                      <span>
                        {link.title}
                        <small>{link.description}</small>
                      </span>
                    </a>
                  )}
                </Show>
              )}
            </For>
          </MenuSection>
          <a class="rx-nav-item rx-nav-login" href={LOGIN_PATH} target="_self">
            Войти
          </a>
        </nav>
        <div class="rx-header-actions">
          <button
            type="button"
            class="rx-icon-button"
            aria-label="Поиск по сайту"
            title="Поиск, Ctrl K"
            onClick={() => {
              closeAll();
              setSearching(true);
            }}
          >
            <SearchIcon width="20" height="20" aria-hidden="true" />
          </button>
          <a
            class="rx-button rx-header-start"
            href={SIGNUP_PATH}
            target="_self"
            onClick={(event) => handleSignupLinkClick(event, SIGNUP_PATH)}
          >
            Начать
          </a>
          <button
            ref={burger}
            type="button"
            class="rx-icon-button rx-burger"
            aria-label={phoneOpen() ? 'Закрыть меню' : 'Открыть меню'}
            aria-expanded={phoneOpen()}
            aria-controls={navigationId}
            onClick={() => {
              const next = !phoneOpen();
              closeAll();
              setPhoneOpen(next);
            }}
          >
            <Show
              when={phoneOpen()}
              fallback={<List width="22" height="22" aria-hidden="true" />}
            >
              <Close width="22" height="22" aria-hidden="true" />
            </Show>
          </button>
        </div>
      </div>
      <DemoBookingDialog />
      <Show when={searching()}>
        <Suspense>
          <SiteSearchDialog onClose={() => setSearching(false)} />
        </Suspense>
      </Show>
    </header>
  );
}
