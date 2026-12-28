import { useLocation, useSearchParams } from '@solidjs/router';
import { createMemo, For, onMount, Show } from 'solid-js';
import { setPageSeo } from '../../../app/utils/utilSeo';
import {
  CHANGE_KINDS,
  type Changelog,
  type ChangelogRelease,
  filterReleases,
  formatDay,
  KIND_LABELS,
  parseFilter,
  releaseAnchor,
  releaseHeading,
  usedAreas,
} from '../core/changelog';
import '../../marketing/components/light-page.css';
import published from '../data/changelog.json';
import './changelog.css';

const EARLIER_CHANGES = '/docs/changelog/introduction';

function Release(props: { release: ChangelogRelease; repository: string }) {
  const anchor = () => releaseAnchor(props.release);
  return (
    <article
      class="changelog-release"
      id={anchor()}
      aria-labelledby={`${anchor()}-title`}
    >
      <a class="changelog-date" href={`#${anchor()}`}>
        <time dateTime={props.release.date}>
          {formatDay(props.release.date)}
        </time>
      </a>
      <div>
        <h2 id={`${anchor()}-title`}>{releaseHeading(props.release)}</h2>
        <ul>
          <For each={props.release.entries}>
            {(entry) => (
              <li>
                <span class="changelog-kind" data-kind={entry.kind}>
                  {KIND_LABELS[entry.kind]}
                </span>
                <div>
                  <p>
                    <strong>{entry.title}.</strong> {entry.text}
                  </p>
                  <p class="changelog-meta">
                    {entry.areas.join(', ')}
                    <a
                      href={`https://github.com/${props.repository}/pull/${entry.pull}`}
                      aria-label={`Изменение ${entry.pull} на GitHub`}
                    >
                      #{entry.pull}
                    </a>
                  </p>
                </div>
              </li>
            )}
          </For>
        </ul>
      </div>
    </article>
  );
}

export default function ChangelogPage() {
  const changelog = published as Changelog;
  const releases = changelog.releases.filter(
    (release) => release.entries.length > 0
  );

  setPageSeo({
    title: 'Что нового · Rox',
    description:
      'Новые возможности, улучшения и исправления Rox, которые уже работают в приложении.',
    path: '/changelog',
    lang: 'ru',
    // An empty page has nothing to offer in search results.
    noindex: releases.length === 0,
  });

  const location = useLocation();
  const [, setSearchParams] = useSearchParams();
  const filter = createMemo(() => parseFilter(location.search));
  let kindFilter!: HTMLSelectElement;
  const visible = createMemo(() => filterReleases(releases, filter()));

  // The page scrolls inside its own container and renders after the browser
  // has looked for the target of the link.
  onMount(() => {
    const target = location.hash.slice(1);
    if (target) document.getElementById(target)?.scrollIntoView();
  });

  return (
    <div class="light-page changelog" lang="ru">
      <header>
        <h1>Что нового</h1>
        <p>Новые возможности, улучшения и исправления, которые уже работают.</p>
      </header>

      <Show
        when={releases.length > 0}
        fallback={
          <section class="changelog-empty">
            <h2>Скоро здесь появится первая запись</h2>
            <p>
              Изменение попадает сюда, когда оно уже работает в приложении.
              Готовое, но не выпущенное мы не показываем.
            </p>
          </section>
        }
      >
        <div class="changelog-filters" role="group" aria-label="Фильтры">
          <select
            ref={kindFilter}
            aria-label="Вид изменения"
            onChange={(event) =>
              setSearchParams(
                { type: event.currentTarget.value || undefined },
                { replace: true }
              )
            }
          >
            <option value="">Все изменения</option>
            <For each={CHANGE_KINDS}>
              {(kind) => (
                <option value={kind} selected={filter().kind === kind}>
                  {KIND_LABELS[kind]}
                </option>
              )}
            </For>
          </select>
          <select
            aria-label="Раздел"
            onChange={(event) =>
              setSearchParams(
                { area: event.currentTarget.value || undefined },
                { replace: true }
              )
            }
          >
            <option value="">Все разделы</option>
            <For each={usedAreas(releases)}>
              {(area) => (
                <option value={area} selected={filter().area === area}>
                  {area}
                </option>
              )}
            </For>
          </select>
        </div>

        <div aria-live="polite">
          <Show when={visible().length === 0}>
            <section class="changelog-empty">
              <h2>Таких изменений пока нет</h2>
              <p>Попробуйте другой раздел или другой вид изменений.</p>
              <button
                type="button"
                onClick={() => {
                  setSearchParams(
                    { type: undefined, area: undefined },
                    { replace: true }
                  );
                  // The button disappears with the message.
                  kindFilter.focus();
                }}
              >
                Показать все изменения
              </button>
            </section>
          </Show>
        </div>

        <For each={visible()}>
          {(release) => (
            <Release release={release} repository={changelog.repository} />
          )}
        </For>
      </Show>

      <footer>
        <a href={EARLIER_CHANGES}>Более ранние изменения</a>
      </footer>
    </div>
  );
}
