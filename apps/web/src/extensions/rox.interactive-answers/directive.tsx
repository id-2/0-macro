// Safe declarative message-directive renderer and reusable interactive
// choice/form widgets for rox.interactive-answers. Uses only
// `@rox-one/extension-sdk/ui` primitives, semantic tokens, and Solid text
// nodes (zero raw HTML injection, zero raw form elements).

import {
  Badge,
  Button,
  Card,
  Checkbox,
  Input,
  ProgressPill,
  ProgressRing,
  Select,
  Slider,
  ToggleSwitch,
} from '@rox-one/extension-sdk/ui';
import { createSignal, For, Match, Show, Switch } from 'solid-js';

export type DirectiveProps = {
  readonly name: string;
  readonly attrs: Readonly<Record<string, string>>;
  readonly raw: string;
};

export type DirectiveTone = 'neutral' | 'good' | 'warn' | 'bad' | 'info';

export type SafeDirective =
  | {
      kind: 'callout';
      title?: string;
      body: string;
      tone: DirectiveTone;
    }
  | {
      kind: 'metric';
      label: string;
      value: string;
      delta?: string;
      tone: DirectiveTone;
    }
  | {
      kind: 'badge';
      text: string;
      tone: DirectiveTone;
    }
  | {
      kind: 'progress';
      label: string;
      value: number;
      max: number;
    }
  | {
      kind: 'gauge';
      label: string;
      value: number;
      min: number;
      max: number;
      unit?: string;
    }
  | {
      kind: 'divider';
      label?: string;
    }
  | {
      kind: 'key-value';
      title?: string;
      entries: Array<{ key: string; value: string }>;
    }
  | {
      kind: 'steps';
      title?: string;
      items: string[];
    }
  | {
      kind: 'card';
      title: string;
      body?: string;
      url?: string;
      blockedUrl: boolean;
    }
  | {
      kind: 'choice';
      choiceId: string;
      prompt: string;
      options: Array<{ value: string; label: string }>;
      multiple: boolean;
    }
  | {
      kind: 'fallback';
      name: string;
      raw: string;
    };

const MAX_ATTR_TEXT = 500;
const MAX_LIST_ITEMS = 12;

export function isSafeHttpsUrl(raw: string): boolean {
  if (!raw || raw.length > 2048) return false;
  if (/[\s<>"'\\`]/.test(raw)) return false;
  for (let i = 0; i < raw.length; i += 1) {
    const code = raw.charCodeAt(i);
    if (code <= 0x1f || code === 0x7f) return false;
  }
  if (!/^https:\/\//i.test(raw)) return false;
  const authority = raw.slice(8).split(/[/?#]/, 1)[0] ?? '';
  return authority.length > 0 && !authority.includes('@');
}

function clampText(raw: string | undefined, max = MAX_ATTR_TEXT): string {
  if (!raw) return '';
  return raw.slice(0, max);
}

function parseTone(raw: string | undefined): DirectiveTone {
  switch (raw?.toLowerCase()) {
    case 'good':
    case 'success':
      return 'good';
    case 'warn':
    case 'warning':
      return 'warn';
    case 'bad':
    case 'error':
    case 'danger':
      return 'bad';
    case 'info':
      return 'info';
    default:
      return 'neutral';
  }
}

function parseNumber(raw: string | undefined, fallback: number): number {
  if (!raw) return fallback;
  const parsed = Number(raw);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function splitList(raw: string | undefined): string[] {
  if (!raw) return [];
  return raw
    .split('|')
    .map((part) => clampText(part.trim(), 120))
    .filter((part) => part.length > 0)
    .slice(0, MAX_LIST_ITEMS);
}

function parseKeyValues(
  attrs: Readonly<Record<string, string>>
): Array<{ key: string; value: string }> {
  const packed = attrs.entries;
  if (packed) {
    return splitList(packed)
      .map((pair) => {
        const sep = pair.indexOf('=');
        if (sep <= 0) return undefined;
        return {
          key: pair.slice(0, sep).trim(),
          value: pair.slice(sep + 1).trim(),
        };
      })
      .filter(
        (entry): entry is { key: string; value: string } => entry !== undefined
      );
  }
  return Object.entries(attrs)
    .filter(([key]) => key !== 'title')
    .slice(0, MAX_LIST_ITEMS)
    .map(([key, value]) => ({
      key: clampText(key, 80),
      value: clampText(value, MAX_ATTR_TEXT),
    }));
}

function toneSurfaceClass(tone: DirectiveTone): string {
  switch (tone) {
    case 'good':
      return 'border-success/35 bg-success-bg';
    case 'warn':
      return 'border-warning/35 bg-warning-bg';
    case 'bad':
      return 'border-failure/35 bg-failure-bg';
    case 'info':
      return 'border-accent/35 bg-accent-bg';
    default:
      return 'border-edge-muted bg-control';
  }
}

function toneTextClass(tone: DirectiveTone): string {
  switch (tone) {
    case 'good':
      return 'text-success-ink';
    case 'warn':
      return 'text-warning-ink';
    case 'bad':
      return 'text-failure-ink';
    case 'info':
      return 'text-accent';
    default:
      return 'text-ink-muted';
  }
}

function toneBadgeVariant(tone: DirectiveTone) {
  switch (tone) {
    case 'good':
      return 'success';
    case 'info':
      return 'accent';
    case 'warn':
    case 'bad':
      return 'outline';
    default:
      return 'secondary';
  }
}

export function parseSafeDirective(input: DirectiveProps): SafeDirective {
  const attrs = input.attrs;
  switch (input.name) {
    case 'callout':
      return {
        kind: 'callout',
        title: attrs.title ? clampText(attrs.title, 200) : undefined,
        body: clampText(attrs.body ?? attrs.text ?? input.raw),
        tone: parseTone(attrs.tone),
      };
    case 'metric':
      return {
        kind: 'metric',
        label: clampText(attrs.label ?? 'Metric', 120),
        value: clampText(attrs.value ?? '', 120),
        delta: attrs.delta ? clampText(attrs.delta, 64) : undefined,
        tone: parseTone(attrs.tone),
      };
    case 'badge':
      return {
        kind: 'badge',
        text: clampText(attrs.text ?? attrs.label ?? 'Status', 80),
        tone: parseTone(attrs.tone),
      };
    case 'progress': {
      const max = Math.max(1e-9, parseNumber(attrs.max, 100));
      const value = Math.max(0, Math.min(max, parseNumber(attrs.value, 0)));
      return {
        kind: 'progress',
        label: clampText(attrs.label ?? 'Progress', 120),
        value,
        max,
      };
    }
    case 'gauge': {
      const min = parseNumber(attrs.min, 0);
      const rawMax = parseNumber(attrs.max, 100);
      const max = rawMax > min ? rawMax : min + 1;
      const value = Math.max(min, Math.min(max, parseNumber(attrs.value, min)));
      return {
        kind: 'gauge',
        label: clampText(attrs.label ?? 'Gauge', 120),
        value,
        min,
        max,
        unit: attrs.unit ? clampText(attrs.unit, 24) : undefined,
      };
    }
    case 'divider':
      return {
        kind: 'divider',
        label: attrs.label ? clampText(attrs.label, 120) : undefined,
      };
    case 'key-value':
      return {
        kind: 'key-value',
        title: attrs.title ? clampText(attrs.title, 120) : undefined,
        entries: parseKeyValues(attrs),
      };
    case 'steps':
      return {
        kind: 'steps',
        title: attrs.title ? clampText(attrs.title, 120) : undefined,
        items: splitList(attrs.items),
      };
    case 'card': {
      const rawUrl = attrs.url;
      const safe = rawUrl ? isSafeHttpsUrl(rawUrl) : false;
      return {
        kind: 'card',
        title: clampText(attrs.title ?? attrs.label ?? 'Card', 200),
        body: attrs.body ? clampText(attrs.body) : undefined,
        url: safe ? rawUrl : undefined,
        blockedUrl: Boolean(rawUrl && !safe),
      };
    }
    case 'choice': {
      const options = splitList(attrs.options).map((label, index) => ({
        value: `opt-${index + 1}`,
        label,
      }));
      return {
        kind: 'choice',
        choiceId: clampText(attrs.id ?? 'directive-choice', 64),
        prompt: clampText(
          attrs.prompt ?? attrs.title ?? 'Choose an option',
          200
        ),
        options,
        multiple: attrs.multiple === 'true',
      };
    }
    default:
      return {
        kind: 'fallback',
        name: clampText(input.name, 64),
        raw: clampText(input.raw),
      };
  }
}

export type InteractiveChoiceWidgetProps = {
  readonly prompt: string;
  readonly options: ReadonlyArray<{ value: string; label: string }>;
  readonly multiple?: boolean;
  readonly onSubmit?: (values: string[]) => void;
};

/**
 * Interactive choice widget composed strictly from `@rox-one/extension-sdk/ui`
 * primitives (zero raw `<button>`/`<input>`/`<select>`/`<textarea>`).
 */
export function InteractiveChoiceWidget(props: InteractiveChoiceWidgetProps) {
  const [selected, setSelected] = createSignal<string[]>([]);
  const [submitted, setSubmitted] = createSignal(false);

  const toggle = (value: string, checked: boolean) => {
    if (submitted()) return;
    setSelected((current) => {
      if (!props.multiple) return checked ? [value] : [];
      if (checked)
        return current.includes(value) ? current : [...current, value];
      return current.filter((item) => item !== value);
    });
  };

  const handleSubmit = () => {
    if (!props.onSubmit || submitted() || selected().length === 0) return;
    setSubmitted(true);
    props.onSubmit(selected());
  };

  return (
    <Card variant="outlined" class="p-3" data-testid="ext-ia-choice">
      <div class="flex flex-col gap-2">
        <span class="text-ink text-sm font-medium">{props.prompt}</span>
        <For each={props.options}>
          {(option) => (
            <Checkbox
              size="sm"
              checked={selected().includes(option.value)}
              disabled={submitted() || !props.onSubmit}
              onChange={(checked: boolean) => toggle(option.value, checked)}
            >
              {option.label}
            </Checkbox>
          )}
        </For>
        <Show
          when={props.onSubmit}
          fallback={
            <span class="text-ink-extra-muted text-xs">
              Answer in your reply.
            </span>
          }
        >
          <div class="flex items-center gap-2">
            <Button
              size="sm"
              variant="primary"
              disabled={submitted() || selected().length === 0}
              onClick={handleSubmit}
            >
              Submit
            </Button>
            <Show when={submitted()}>
              <Badge size="xs" variant="success">
                Selection recorded
              </Badge>
            </Show>
          </div>
        </Show>
      </div>
    </Card>
  );
}

export type InteractiveFormWidgetProps = {
  readonly title: string;
  readonly onSubmit?: (values: {
    note: string;
    enabled: boolean;
    scale: number;
    mode: string;
  }) => void;
};

/**
 * Compact declarative form example using only `@rox-one/extension-sdk/ui`
 * controls (`Input`, `ToggleSwitch`, `Slider`, `Select`, `Button`).
 */
export function InteractiveFormWidget(props: InteractiveFormWidgetProps) {
  const [note, setNote] = createSignal('');
  const [enabled, setEnabled] = createSignal(false);
  const [scale, setScale] = createSignal(5);
  const [mode, setMode] = createSignal('standard');
  const modes = [
    { value: 'standard', label: 'Standard' },
    { value: 'concise', label: 'Concise' },
  ];

  return (
    <Card variant="outlined" class="p-3" data-testid="ext-ia-form">
      <div class="flex flex-col gap-2.5">
        <span class="text-ink text-sm font-semibold">{props.title}</span>
        <Input
          size="sm"
          value={note()}
          placeholder="Optional note"
          aria-label="Optional note"
          onInput={(event: InputEvent & { currentTarget: HTMLInputElement }) =>
            setNote(event.currentTarget.value)
          }
        />
        <ToggleSwitch
          size="sm"
          checked={enabled()}
          label="Include summary"
          onChange={(next: boolean) => setEnabled(next)}
        />
        <Slider
          minValue={1}
          maxValue={10}
          step={1}
          value={[scale()]}
          aria-label="Detail level"
          onChange={(values: number[]) => {
            if (typeof values[0] === 'number') setScale(values[0]);
          }}
        />
        <Select
          options={modes}
          optionValue="value"
          optionTextValue="label"
          value={modes.find((item) => item.value === mode()) ?? null}
          aria-label="Response mode"
          onChange={(option: { value: string; label: string } | null) => {
            if (option) setMode(option.value);
          }}
        />
        <Button
          size="sm"
          variant="primary"
          disabled={!props.onSubmit}
          onClick={() =>
            props.onSubmit?.({
              note: note(),
              enabled: enabled(),
              scale: scale(),
              mode: mode(),
            })
          }
        >
          Submit
        </Button>
      </div>
    </Card>
  );
}

/**
 * Renders a standalone `::name{attr="val"}` message directive via safe
 * declarative `@rox-one/extension-sdk/ui` components.
 */
export function MessageDirectiveView(props: DirectiveProps) {
  const parsed = () => parseSafeDirective(props);

  return (
    <Switch>
      <Match when={parsed().kind === 'callout' ? parsed() : undefined}>
        {(item) => {
          const callout = () =>
            item() as Extract<SafeDirective, { kind: 'callout' }>;
          return (
            <Card
              variant="outlined"
              role="note"
              class={`p-3 ${toneSurfaceClass(callout().tone)}`}
              data-testid="ext-ia-directive-callout"
            >
              <div class="flex flex-col gap-1">
                <Show when={callout().title}>
                  {(title) => (
                    <span
                      class={`text-sm font-semibold ${toneTextClass(callout().tone)}`}
                    >
                      {title()}
                    </span>
                  )}
                </Show>
                <span class="text-ink text-sm">{callout().body}</span>
              </div>
            </Card>
          );
        }}
      </Match>
      <Match when={parsed().kind === 'metric' ? parsed() : undefined}>
        {(item) => {
          const metric = () =>
            item() as Extract<SafeDirective, { kind: 'metric' }>;
          return (
            <Card
              variant="outlined"
              class="p-3"
              data-testid="ext-ia-directive-metric"
            >
              <div class="flex flex-col gap-0.5">
                <span class="text-ink-muted text-xs font-medium">
                  {metric().label}
                </span>
                <div class="flex items-baseline gap-2">
                  <span class="text-ink text-lg font-semibold tabular-nums">
                    {metric().value}
                  </span>
                  <Show when={metric().delta}>
                    {(delta) => (
                      <span
                        class={`text-xs font-medium ${toneTextClass(metric().tone)}`}
                      >
                        {delta()}
                      </span>
                    )}
                  </Show>
                </div>
              </div>
            </Card>
          );
        }}
      </Match>
      <Match when={parsed().kind === 'badge' ? parsed() : undefined}>
        {(item) => {
          const badge = () =>
            item() as Extract<SafeDirective, { kind: 'badge' }>;
          return (
            <span data-testid="ext-ia-directive-badge">
              <Badge size="sm" variant={toneBadgeVariant(badge().tone)}>
                {badge().text}
              </Badge>
            </span>
          );
        }}
      </Match>
      <Match when={parsed().kind === 'progress' ? parsed() : undefined}>
        {(item) => {
          const progress = () =>
            item() as Extract<SafeDirective, { kind: 'progress' }>;
          return (
            <Card
              variant="outlined"
              class="p-2.5"
              data-testid="ext-ia-directive-progress"
            >
              <div class="flex items-center justify-between gap-2">
                <span class="text-ink text-xs font-medium">
                  {progress().label}
                </span>
                <ProgressPill
                  value={progress().value}
                  max={progress().max}
                  label={`${Math.round((progress().value / progress().max) * 100)}%`}
                />
              </div>
            </Card>
          );
        }}
      </Match>
      <Match when={parsed().kind === 'gauge' ? parsed() : undefined}>
        {(item) => {
          const gauge = () =>
            item() as Extract<SafeDirective, { kind: 'gauge' }>;
          const fraction = () =>
            (gauge().value - gauge().min) / (gauge().max - gauge().min);
          return (
            <Card
              variant="outlined"
              class="p-2.5"
              data-testid="ext-ia-directive-gauge"
            >
              <div class="flex items-center gap-2.5">
                <ProgressRing size="md" fraction={fraction()} />
                <div class="flex flex-col">
                  <span class="text-ink text-sm font-semibold tabular-nums">
                    {gauge().value}
                    {gauge().unit ? ` ${gauge().unit}` : ''}
                  </span>
                  <span class="text-ink-muted text-xs">{gauge().label}</span>
                </div>
              </div>
            </Card>
          );
        }}
      </Match>
      <Match when={parsed().kind === 'divider' ? parsed() : undefined}>
        {(item) => {
          const divider = () =>
            item() as Extract<SafeDirective, { kind: 'divider' }>;
          return (
            <div
              role="separator"
              class="flex w-full items-center gap-2 py-1"
              data-testid="ext-ia-directive-divider"
            >
              <span class="h-px flex-1 bg-edge-muted" aria-hidden="true" />
              <Show when={divider().label}>
                {(label) => (
                  <>
                    <span class="text-ink-extra-muted text-xxs uppercase">
                      {label()}
                    </span>
                    <span
                      class="h-px flex-1 bg-edge-muted"
                      aria-hidden="true"
                    />
                  </>
                )}
              </Show>
            </div>
          );
        }}
      </Match>
      <Match when={parsed().kind === 'key-value' ? parsed() : undefined}>
        {(item) => {
          const kv = () =>
            item() as Extract<SafeDirective, { kind: 'key-value' }>;
          return (
            <Card
              variant="outlined"
              class="p-3"
              data-testid="ext-ia-directive-key-value"
            >
              <div class="flex flex-col gap-1.5">
                <Show when={kv().title}>
                  {(title) => (
                    <span class="text-ink text-xs font-semibold">
                      {title()}
                    </span>
                  )}
                </Show>
                <dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-xs">
                  <For each={kv().entries}>
                    {(entry) => (
                      <>
                        <dt class="text-ink-muted font-medium">{entry.key}</dt>
                        <dd class="text-ink">{entry.value}</dd>
                      </>
                    )}
                  </For>
                </dl>
              </div>
            </Card>
          );
        }}
      </Match>
      <Match when={parsed().kind === 'steps' ? parsed() : undefined}>
        {(item) => {
          const steps = () =>
            item() as Extract<SafeDirective, { kind: 'steps' }>;
          return (
            <Card
              variant="outlined"
              class="p-3"
              data-testid="ext-ia-directive-steps"
            >
              <div class="flex flex-col gap-1.5">
                <Show when={steps().title}>
                  {(title) => (
                    <span class="text-ink text-xs font-semibold">
                      {title()}
                    </span>
                  )}
                </Show>
                <ol class="flex flex-col gap-1 text-xs text-ink">
                  <For each={steps().items}>
                    {(step, index) => (
                      <li>
                        {index() + 1}. {step}
                      </li>
                    )}
                  </For>
                </ol>
              </div>
            </Card>
          );
        }}
      </Match>
      <Match when={parsed().kind === 'card' ? parsed() : undefined}>
        {(item) => {
          const card = () => item() as Extract<SafeDirective, { kind: 'card' }>;
          return (
            <Card
              variant="outlined"
              class="p-3"
              data-testid="ext-ia-directive-card"
            >
              <div class="flex flex-col gap-1">
                <span class="text-ink text-sm font-semibold">
                  {card().title}
                </span>
                <Show when={card().body}>
                  {(body) => (
                    <span class="text-ink-muted text-xs">{body()}</span>
                  )}
                </Show>
                <Show when={card().url}>
                  {(url) => (
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={() => {
                        if (
                          isSafeHttpsUrl(url()) &&
                          typeof window !== 'undefined'
                        ) {
                          window.open(url(), '_blank', 'noopener,noreferrer');
                        }
                      }}
                    >
                      Open link
                    </Button>
                  )}
                </Show>
                <Show when={card().blockedUrl}>
                  <span class="text-failure-ink text-xs">
                    Blocked unsafe address
                  </span>
                </Show>
              </div>
            </Card>
          );
        }}
      </Match>
      <Match when={parsed().kind === 'choice' ? parsed() : undefined}>
        {(item) => {
          const choice = () =>
            item() as Extract<SafeDirective, { kind: 'choice' }>;
          return (
            <InteractiveChoiceWidget
              prompt={choice().prompt}
              options={choice().options}
              multiple={choice().multiple}
            />
          );
        }}
      </Match>
      <Match when={true}>
        <Card
          variant="outlined"
          class="p-2.5"
          data-testid="ext-ia-directive-fallback"
        >
          <span class="text-ink-muted font-mono text-xs">{props.raw}</span>
        </Card>
      </Match>
    </Switch>
  );
}
