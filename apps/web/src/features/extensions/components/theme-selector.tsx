import { t } from '@app/lib/i18n';
import { Badge, Button, Select } from '@ui';
import { Show } from 'solid-js';
import type { ActiveTheme } from '../core/types';

export type ThemeChoiceOption = {
  value: string;
  label: string;
  packageId: string | null;
  themeId: string | null;
  tokens: Record<string, string>;
};

/**
 * Single active theme selector for a profile (U20).
 * Keeps extension theme application decoupled from `ContributionKind::Theme`
 * until Phase 3 wires catalog theme specs into `options`.
 */
export function ThemeSelector(props: {
  active: ActiveTheme | null;
  options: ThemeChoiceOption[];
  busy?: boolean;
  onSelect: (option: ThemeChoiceOption) => void;
  onReset: () => void;
}) {
  const builtinOption = (): ThemeChoiceOption => ({
    value: 'builtin',
    label: t('extensions.themeBuiltin'),
    packageId: null,
    themeId: null,
    tokens: {},
  });

  const allOptions = () => [builtinOption(), ...props.options];
  const selected = () => {
    const active = props.active;
    if (!active) return allOptions()[0];
    const key = `${active.packageId}/${active.themeId}`;
    return (
      allOptions().find((opt) => opt.value === key) ?? {
        value: key,
        label: key,
        packageId: active.packageId,
        themeId: active.themeId,
        tokens: active.tokens,
      }
    );
  };

  return (
    <section
      aria-labelledby="extension-theme-title"
      class="flex flex-col gap-2 rounded-lg border border-edge-muted bg-surface p-3"
      data-section="theme"
    >
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h2 id="extension-theme-title" class="text-sm font-semibold text-ink">
          {t('extensions.themeTitle')}
        </h2>
        <Badge size="xs" variant={props.active ? 'success' : 'secondary'}>
          {props.active
            ? t('extensions.themeActiveBadge')
            : t('extensions.themeBuiltin')}
        </Badge>
      </div>
      <p class="text-xs text-ink-muted">{t('extensions.themeSubtitle')}</p>
      <div class="flex flex-wrap items-center gap-2">
        <div class="w-64 max-w-full">
          <Select<ThemeChoiceOption>
            options={allOptions()}
            optionValue="value"
            optionTextValue="label"
            value={selected()}
            disabled={props.busy}
            onChange={(next) => {
              if (!next) return;
              if (next.packageId === null) props.onReset();
              else props.onSelect(next);
            }}
            aria-label={t('extensions.themeTitle')}
          >
            <Select.Trigger>
              <Select.Value<ThemeChoiceOption>>
                {(state) => state.selectedOption()?.label ?? ''}
              </Select.Value>
              <Select.Icon />
            </Select.Trigger>
            <Select.Content>
              <Select.Listbox />
            </Select.Content>
          </Select>
        </div>
        <Show when={props.active}>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            disabled={props.busy}
            onClick={() => props.onReset()}
          >
            {t('extensions.themeReset')}
          </Button>
        </Show>
      </div>
    </section>
  );
}
