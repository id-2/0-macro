// Settings preview view for `rox.theme-ocean-dark`.
import type { ComponentProps } from '@rox-one/extension-sdk';
import { Badge, Card, Surface } from '@rox-one/extension-sdk/ui';
import { For } from 'solid-js';
import { auditOceanDarkContrast, getOceanDarkTheme } from './model';

export function PreviewPage(props: ComponentProps) {
  const theme = getOceanDarkTheme();
  const report = auditOceanDarkContrast();
  const allPass = report.every((row) => row.passesAa);
  const tokenEntries = Object.entries(theme.tokens);

  return (
    <section
      class="flex flex-col gap-3 text-sm text-ink"
      data-testid="ocean-dark-preview"
    >
      <Card variant="outlined">
        <Card.Header>
          <div class="flex flex-wrap items-center justify-between gap-2">
            <Card.Title>{props.host.ui.t('panel_preview')}</Card.Title>
            <Badge
              variant={allPass ? 'success' : 'outline'}
              size="xs"
              data-testid="ocean-dark-aa-status"
            >
              {allPass
                ? props.host.ui.t('ui_aa_pass')
                : props.host.ui.t('ui_aa_check')}
            </Badge>
          </div>
          <Card.Description>
            {props.host.ui.t('help_overview')}
          </Card.Description>
        </Card.Header>
        <Card.Body class="flex flex-col gap-3">
          <Surface
            class="flex flex-col gap-2 rounded-xl border p-3"
            data-testid="ocean-dark-sample"
            style={{
              background: theme.tokens['--rox-surface-0'],
              color: theme.tokens['--rox-content-0'],
              'border-color': theme.tokens['--rox-edge'],
            }}
          >
            <div class="flex flex-wrap items-center justify-between gap-2">
              <span class="text-sm font-medium">
                {props.host.ui.t(theme.labelKey)}
              </span>
              <span
                class="rounded-md px-2 py-0.5 text-xs font-medium"
                style={{
                  background: theme.tokens['--rox-accent'],
                  color: theme.tokens['--rox-accent-fg'],
                }}
              >
                {props.host.ui.t('ui_sample_accent')}
              </span>
            </div>
            <div
              class="rounded-lg border px-2.5 py-2 text-xs"
              style={{
                background: theme.tokens['--rox-message'],
                color: theme.tokens['--rox-message-fg'],
                'border-color': theme.tokens['--rox-edge-muted'],
              }}
            >
              {props.host.ui.t('ui_sample_message')}
            </div>
            <div
              class="rounded-lg border px-2.5 py-1.5 text-xs"
              style={{
                background: theme.tokens['--rox-input'],
                color: theme.tokens['--rox-input-fg'],
                'border-color': theme.tokens['--rox-edge'],
              }}
            >
              {props.host.ui.t('ui_sample_input')}
            </div>
          </Surface>

          <div class="flex flex-col gap-1.5">
            <span class="text-xs font-medium text-ink-muted">
              {props.host.ui.t('ui_contrast_heading')}
            </span>
            <ul class="flex flex-col gap-1">
              <For each={report}>
                {(row) => (
                  <li class="flex items-center justify-between gap-2 rounded-md border border-edge-muted bg-surface px-2.5 py-1 text-xs">
                    <code class="text-ink">{row.id}</code>
                    <div class="flex items-center gap-2">
                      <span class="text-ink-muted">{row.ratio}:1</span>
                      <Badge
                        variant={row.passesAa ? 'success' : 'outline'}
                        size="xs"
                      >
                        {row.passesAa
                          ? props.host.ui.t('ui_pass_badge')
                          : props.host.ui.t('ui_fail_badge')}
                      </Badge>
                    </div>
                  </li>
                )}
              </For>
            </ul>
          </div>

          <div class="flex flex-col gap-1.5">
            <span class="text-xs font-medium text-ink-muted">
              {props.host.ui.t('ui_tokens_heading')}
            </span>
            <ul class="grid grid-cols-1 gap-1 sm:grid-cols-2">
              <For each={tokenEntries}>
                {([token, value]) => (
                  <li class="flex items-center justify-between gap-2 rounded-md border border-edge-muted bg-surface px-2 py-1 text-xs">
                    <code class="truncate text-ink">{token}</code>
                    <span class="flex shrink-0 items-center gap-1.5">
                      <span
                        class="size-3 rounded-sm border border-edge-muted"
                        style={{ background: value }}
                      />
                      <code class="text-ink-muted">{value}</code>
                    </span>
                  </li>
                )}
              </For>
            </ul>
          </div>
        </Card.Body>
      </Card>
    </section>
  );
}
