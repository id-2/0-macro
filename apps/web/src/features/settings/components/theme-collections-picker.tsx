import { SearchBar } from '@app/components/view-shell';
import { t } from '@app/lib/i18n';
import { isThemeOffered } from '@app/signal/global-defaults';
import CheckIcon from '@icon/system/regular/check.svg';
import { DEFAULT_THEMES, ROX_EXTENDED_THEMES } from '@theme/themes';
import type { ThemeColorMode, ThemeV3 } from '@theme/types/themeTypes';
import { themeCssVars } from '@theme/utils/themeCssVars';
import { themeDisplayName } from '@theme/utils/themeDisplayName';
import { cn, Tabs } from '@ui';
import { createMemo, createSignal, For, Show } from 'solid-js';

const BUILT_IN_THEMES: readonly ThemeV3[] = [
  ...DEFAULT_THEMES,
  ...ROX_EXTENDED_THEMES,
];

const themesOf = (mode: ThemeColorMode) =>
  BUILT_IN_THEMES.filter((theme) => theme.mode === mode);

/** Synchronizes `<meta name="theme-color">` on mobile browsers with the active theme rail color. */
export function syncThemeColorMeta(theme: ThemeV3): void {
  if (typeof document === 'undefined') return;
  const color =
    theme.colorTokens['rail-bg'] ??
    theme.colorTokens.page ??
    theme.colorTokens['surface-0'];
  if (!color) return;

  let meta = document.querySelector<HTMLMetaElement>(
    'meta[name="theme-color"]'
  );
  if (!meta) {
    meta = document.createElement('meta');
    meta.name = 'theme-color';
    document.head.appendChild(meta);
  }
  meta.content = color;
}

function CollectionThemePreview(props: { theme: ThemeV3 }) {
  // Themes from before the coloured rail leave its colours out.
  const railColor = (
    token: keyof ThemeV3['colorTokens'],
    fallback: keyof ThemeV3['colorTokens']
  ) => props.theme.colorTokens[token] ?? props.theme.colorTokens[fallback];

  return (
    <div
      data-theme-light={String(props.theme.mode === 'light')}
      class="relative h-16 w-full overflow-hidden rounded-lg border border-edge-muted"
      style={{
        ...themeCssVars(props.theme),
        '--color-panel': props.theme.colorTokens.panel,
        background: railColor('rail-bg', 'surface-0'),
      }}
    >
      <div class="flex h-full w-full">
        {/* Rail strip */}
        <div
          class="flex w-[22%] flex-col items-center gap-1.5 border-r p-1.5"
          style={{
            background: railColor('rail-bg', 'surface-0'),
            'border-color': railColor('rail-edge', 'edge-muted'),
          }}
        >
          <span
            class="size-3 rounded-md"
            style={{
              background: railColor('rail-active', 'accent'),
            }}
          />
          <span
            class="size-2 rounded-sm opacity-65"
            style={{
              background: railColor('rail-ink', 'content-2'),
            }}
          />
          <span
            class="mt-auto size-2 rounded-full"
            style={{
              background: railColor('rail-badge', 'accent'),
            }}
          />
        </div>
        {/* Panel surface */}
        <div
          class="flex flex-1 flex-col gap-1.5 p-2"
          style={{
            background: props.theme.colorTokens.panel,
          }}
        >
          <div class="flex items-center gap-1.5">
            <span
              class="h-1.5 w-1/2 rounded-sm"
              style={{
                background: props.theme.colorTokens['content-0'],
                opacity: 0.75,
              }}
            />
            <span
              class="ml-auto h-1.5 w-4 rounded-sm"
              style={{
                background: props.theme.colorTokens.accent,
              }}
            />
          </div>
          <span
            class="h-1 w-4/5 rounded-sm"
            style={{
              background: props.theme.colorTokens['content-2'],
              opacity: 0.45,
            }}
          />
          <div
            class="mt-auto flex items-center justify-between rounded border px-1.5 py-1"
            style={{
              background: props.theme.colorTokens['surface-0'],
              'border-color': props.theme.colorTokens.edge,
            }}
          >
            <span
              class="h-1 w-2/3 rounded-sm"
              style={{
                background: props.theme.colorTokens['content-2'],
                opacity: 0.35,
              }}
            />
            <span
              class="size-2 rounded-full"
              style={{
                background: props.theme.colorTokens.accent,
              }}
            />
          </div>
        </div>
      </div>
    </div>
  );
}

/**
 * Whether a theme is on screen now, or is kept for the other mode and will
 * show once the device or the person switches to it.
 */
type ThemeUse = 'applied' | 'stored' | 'none';

function ThemeCard(props: {
  theme: ThemeV3;
  use: ThemeUse;
  onSelect: (theme: ThemeV3) => void;
}) {
  const note = () => {
    if (props.use === 'applied') return t('settingsAppearance.appliedNow');
    if (props.use === 'stored') {
      return props.theme.mode === 'light'
        ? t('settingsAppearance.usedInLight')
        : t('settingsAppearance.usedInDark');
    }
    return undefined;
  };
  return (
    <button
      type="button"
      aria-pressed={props.use !== 'none'}
      data-theme-id={props.theme.id}
      data-theme-use={props.use}
      onClick={() => props.onSelect(props.theme)}
      class={cn(
        'group flex min-w-0 flex-col gap-1.5 rounded-xl border p-2 text-left transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent',
        props.use === 'applied'
          ? 'border-accent/50 bg-selected'
          : 'border-edge-muted bg-panel hover:border-edge hover:bg-hover',
        props.use === 'stored' && 'border-edge'
      )}
    >
      <CollectionThemePreview theme={props.theme} />
      <span class="flex min-w-0 items-start justify-between gap-1.5 px-0.5">
        <span class="min-w-0 break-words text-xs text-ink">
          {themeDisplayName(props.theme)}
        </span>
        <Show when={props.use === 'applied'}>
          <CheckIcon class="mt-px size-3.5 shrink-0 text-accent-ink" />
        </Show>
      </span>
      <Show
        when={note()}
        fallback={
          <Show when={props.theme.collection === 'accessibility'}>
            <span class="px-0.5 text-[11px] text-ink-muted">
              {t('settingsAppearance.highContrast')}
            </span>
          </Show>
        }
      >
        <span class="px-0.5 text-[11px] text-ink-muted">{note()}</span>
      </Show>
    </button>
  );
}

/** Every built-in theme, in one light and one dark collection. */
export function ThemeCollectionsPicker(props: {
  /** The theme on screen now. */
  appliedThemeId: string;
  /** The themes kept for each mode. */
  lightThemeId: string;
  darkThemeId: string;
  onSelectTheme: (theme: ThemeV3) => void;
}) {
  const appliedMode = () =>
    BUILT_IN_THEMES.find((theme) => theme.id === props.appliedThemeId)?.mode ??
    (props.appliedThemeId === props.lightThemeId ? 'light' : 'dark');
  // Opens on the collection of the current theme, then follows the person.
  const [picked, setPicked] = createSignal<ThemeColorMode>();
  const [search, setSearch] = createSignal('');
  const mode = () => picked() ?? appliedMode();

  const useOf = (theme: ThemeV3): ThemeUse => {
    if (theme.id === props.appliedThemeId) return 'applied';
    const stored =
      theme.mode === 'light' ? props.lightThemeId : props.darkThemeId;
    return theme.id === stored ? 'stored' : 'none';
  };

  // A theme taken out of the offer stays listed for people who use it.
  const offered = (theme: ThemeV3) =>
    isThemeOffered(theme.id) || useOf(theme) !== 'none';

  const matching = (candidates: readonly ThemeV3[]) => {
    const themes = candidates.filter(offered);
    const query = search().trim().toLowerCase();
    if (!query) return themes;
    return themes.filter(
      (theme) =>
        themeDisplayName(theme).toLowerCase().includes(query) ||
        (theme.collection === 'accessibility' &&
          t('settingsAppearance.highContrast').toLowerCase().includes(query))
    );
  };
  const light = createMemo(() => matching(themesOf('light')));
  const dark = createMemo(() => matching(themesOf('dark')));
  const visible = () => (mode() === 'light' ? light() : dark());

  const handleSelect = (theme: ThemeV3) => {
    // The page keeps showing this collection, whichever theme is applied.
    setPicked(theme.mode);
    props.onSelectTheme(theme);
  };

  return (
    <div class="flex flex-col gap-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <Tabs
          aria-label={t('settingsAppearance.collectionLabel')}
          size="sm"
          options={[
            {
              value: 'light' as const,
              label: t('settingsAppearance.collectionLight'),
              count: light().length,
            },
            {
              value: 'dark' as const,
              label: t('settingsAppearance.collectionDark'),
              count: dark().length,
            },
          ]}
          value={mode()}
          onChange={setPicked}
        />
        <SearchBar
          size="sm"
          class="w-56 max-w-full touch:h-11"
          inputClass="text-xs touch:text-base"
          label={t('settingsAppearance.findTheme')}
          placeholder={t('settingsAppearance.findTheme')}
          value={search()}
          onValueChange={setSearch}
        />
      </div>
      <span class="sr-only" aria-live="polite">
        {t('settingsAppearance.themesFound', { count: visible().length })}
      </span>
      <Show
        when={visible().length > 0}
        fallback={
          <p class="py-6 text-center text-sm text-ink-muted">
            {t('settingsAppearance.noThemesMatch', { query: search() })}
          </p>
        }
      >
        <div class="grid grid-cols-[repeat(auto-fill,minmax(8.5rem,1fr))] gap-2.5">
          <For each={visible()}>
            {(theme) => (
              <ThemeCard
                theme={theme}
                use={useOf(theme)}
                onSelect={handleSelect}
              />
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}
