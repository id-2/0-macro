import CaretDown from '@icon/system/regular/caret-down.svg';
import { For, Show } from 'solid-js';
import { SiteIcon } from '../../marketing/components/SiteIcon';
import { sectionOf, sections } from '../core/sections';

/** The sections of the documentation. The one with the current page is open. */
export function DocsSections(props: { current?: string; counts?: boolean }) {
  return (
    <For each={sections}>
      {(section) => (
        <details
          class="docs-section"
          open={!!props.current && sectionOf(props.current) === section}
        >
          <summary>
            <SiteIcon name={section.icon} size={18} />
            <span>{section.title}</span>
            <Show when={props.counts}>
              <small>{section.pages.length}</small>
            </Show>
            <CaretDown width="16" height="16" aria-hidden="true" />
          </summary>
          <For each={section.pages}>
            {(page) => (
              <a
                href={page.href}
                aria-current={page.slug === props.current ? 'page' : undefined}
              >
                {page.navTitle}
              </a>
            )}
          </For>
        </details>
      )}
    </For>
  );
}
