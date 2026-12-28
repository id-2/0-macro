import SearchIcon from '@icon/system/regular/magnifying-glass.svg';
import Close from '@icon/system/regular/x.svg';
import {
  createMemo,
  createResource,
  createSignal,
  createUniqueId,
  For,
  onMount,
  Show,
} from 'solid-js';
import { createPageSearch } from '../core/page-search';
import './site-search.css';

/** «1 страница», «3 страницы», «8 страниц». */
function countLabel(count: number) {
  const forms = { one: 'страница', few: 'страницы' };
  const rule = new Intl.PluralRules('ru').select(count);
  return `Найдено: ${count} ${forms[rule as keyof typeof forms] ?? 'страниц'}`;
}

/** Search over the website and the docs. Its index loads on first use. */
export function SiteSearch(props: {
  label: string;
  placeholder: string;
  autofocus?: boolean;
  onNavigate?: () => void;
}) {
  const resultsId = createUniqueId();
  const [query, setQuery] = createSignal('');
  const [active, setActive] = createSignal(false);
  const [searchPages] = createResource(
    active,
    async () => (await import('virtual:macro-search')).searchPages
  );
  const searchSite = createMemo(() =>
    createPageSearch(
      searchPages.loading || searchPages.error ? [] : (searchPages() ?? [])
    )
  );
  const results = createMemo(() => searchSite()(query()));
  let root!: HTMLDivElement;
  let input!: HTMLInputElement;
  onMount(() => {
    if (props.autofocus) input.focus();
  });
  const clear = () => {
    setQuery('');
    input.focus();
  };
  const navigate = (event: KeyboardEvent) => {
    if (event.key === 'Escape' && query()) {
      event.preventDefault();
      event.stopPropagation();
      clear();
      return;
    }
    const links = Array.from(
      root.querySelectorAll<HTMLAnchorElement>('.rx-search-result')
    );
    if (event.key === 'Enter' && event.target === input && links.length) {
      event.preventDefault();
      links[0].click();
      return;
    }
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    if (!links.length) return;
    event.preventDefault();
    const index = links.indexOf(document.activeElement as HTMLAnchorElement);
    if (event.key === 'ArrowDown')
      links[Math.min(index + 1, links.length - 1)].focus();
    else if (index < 0) links[links.length - 1].focus();
    else if (index === 0) input.focus();
    else links[index - 1].focus();
  };
  return (
    <div ref={root} class="rx-search" role="search" onKeyDown={navigate}>
      <div class="rx-search-field">
        <SearchIcon width="20" height="20" aria-hidden="true" />
        <input
          ref={input}
          type="search"
          aria-label={props.label}
          aria-controls={query().trim() ? resultsId : undefined}
          autocomplete="off"
          placeholder={props.placeholder}
          value={query()}
          onFocus={() => setActive(true)}
          onInput={(event) => {
            setActive(true);
            setQuery(event.currentTarget.value);
          }}
        />
        <Show when={query()}>
          <button
            type="button"
            class="rx-search-clear"
            aria-label="Очистить поиск"
            onClick={clear}
          >
            <Close width="18" height="18" aria-hidden="true" />
          </button>
        </Show>
      </div>
      <Show when={query().trim()}>
        <div id={resultsId} class="rx-search-results">
          <span class="rx-sr-only" role="status">
            {searchPages.loading ? '' : countLabel(results().length)}
          </span>
          <For each={results()}>
            {(page) => (
              <a
                class="rx-search-result"
                href={page.href}
                onClick={() => props.onNavigate?.()}
              >
                <span>{page.title}</span>
                <small>{page.context}</small>
              </a>
            )}
          </For>
          <Show when={results().length === 0}>
            <p class="rx-search-empty">
              {searchPages.loading
                ? 'Загружаем поиск…'
                : searchPages.error
                  ? 'Поиск не загрузился. Обновите страницу.'
                  : 'Ничего не нашлось. Попробуйте название продукта или тему.'}
            </p>
          </Show>
        </div>
      </Show>
    </div>
  );
}
