import { For, Show } from 'solid-js';
import { FOOTER_GROUPS, isExternal } from '../core/site-links';
import { ThemeToggle } from './ThemeToggle';
import './site-footer.css';

/** Closes every page of the website with its main links and the theme switch. */
export function SiteFooter() {
  return (
    <footer class="rx rx-footer" lang="ru">
      <div class="rx-footer-inner">
        <div class="rx-footer-groups">
          <For each={FOOTER_GROUPS}>
            {(group) => (
              <nav aria-label={group.title}>
                <p>{group.title}</p>
                <ul>
                  <For each={group.links}>
                    {(link) => (
                      <li>
                        <Show
                          when={link.href}
                          fallback={
                            <>
                              {link.title}
                              <span class="rx-soon">Скоро</span>
                            </>
                          }
                        >
                          {(href) => (
                            <a
                              href={href()}
                              target={isExternal(href()) ? '_blank' : undefined}
                              rel={
                                isExternal(href())
                                  ? 'noopener noreferrer'
                                  : undefined
                              }
                            >
                              {link.title}
                            </a>
                          )}
                        </Show>
                      </li>
                    )}
                  </For>
                </ul>
              </nav>
            )}
          </For>
        </div>
        <div class="rx-footer-end">
          <span>© {new Date().getFullYear()} Rox</span>
          <ThemeToggle />
        </div>
      </div>
    </footer>
  );
}
