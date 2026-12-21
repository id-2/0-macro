import { DiffView } from '@app/components/diff-view';
import { QueryChart } from '@app/features/database-query/components/query-chart';
import type { QueryChartData } from '@app/features/database-query/core/query-chart';
import { fireAndForget } from '@core/util/fireAndForget';
import ArrowRightIcon from '@icon/system/regular/arrow-right.svg';
import BellIcon from '@icon/system/regular/bell.svg';
import BugIcon from '@icon/system/regular/bug.svg';
import CalendarIcon from '@icon/system/regular/calendar.svg';
import CaretDownIcon from '@icon/system/regular/caret-down.svg';
import CaretRightIcon from '@icon/system/regular/caret-right.svg';
import CheckIcon from '@icon/system/regular/check.svg';
import CheckCircleIcon from '@icon/system/regular/check-circle.svg';
import ClockIcon from '@icon/system/regular/clock.svg';
import CodeIcon from '@icon/system/regular/code.svg';
import CopyIcon from '@icon/system/regular/copy.svg';
import DatabaseIcon from '@icon/system/regular/database.svg';
import DownloadIcon from '@icon/system/regular/download.svg';
import FileIcon from '@icon/system/regular/file.svg';
import FolderIcon from '@icon/system/regular/folder.svg';
import GearIcon from '@icon/system/regular/gear.svg';
import GitBranchIcon from '@icon/system/regular/git-branch.svg';
import GlobeIcon from '@icon/system/regular/globe.svg';
import InfoIcon from '@icon/system/regular/info.svg';
import LightningIcon from '@icon/system/regular/lightning.svg';
import LinkIcon from '@icon/system/regular/link.svg';
import LockIcon from '@icon/system/regular/lock.svg';
import MinusIcon from '@icon/system/regular/minus.svg';
import PauseIcon from '@icon/system/regular/pause.svg';
import PlayIcon from '@icon/system/regular/play.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import SparkleIcon from '@icon/system/regular/sparkle.svg';
import StarIcon from '@icon/system/regular/star.svg';
import StopIcon from '@icon/system/regular/stop.svg';
import TerminalIcon from '@icon/system/regular/terminal.svg';
import TrashIcon from '@icon/system/regular/trash.svg';
import UploadIcon from '@icon/system/regular/upload.svg';
import UserIcon from '@icon/system/regular/user.svg';
import UsersIcon from '@icon/system/regular/users.svg';
import WarningIcon from '@icon/system/regular/warning.svg';
import WarningCircleIcon from '@icon/system/regular/warning-circle.svg';
import XIcon from '@icon/system/regular/x.svg';
import XCircleIcon from '@icon/system/regular/x-circle.svg';
import type {
  SandboxIconName,
  SandboxSelectOption,
  SandboxStepStatus,
} from '@rox-one/extension-sdk';
import {
  Badge,
  type BadgeVariant,
  Button,
  Card,
  cn,
  Input,
  ProgressPill,
  ProgressRing,
  Select,
  Slider,
  Surface,
  Tabs,
  ToggleSwitch,
} from '@ui';
import {
  type Component,
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  Match,
  on,
  onCleanup,
  Show,
  Switch,
} from 'solid-js';
import { Dynamic } from 'solid-js/web';
import type { PackageId } from '../core/types';
import {
  isSafeSandboxLinkHref,
  type SandboxRenderViewRequest,
  type SandboxUiNode,
  type SandboxUiTone,
  validateSandboxUiNode,
} from './protocol';

export type SandboxViewActionEvent =
  | { readonly kind: 'command'; readonly commandId: string }
  | {
      readonly kind: 'action';
      readonly actionId: string;
      readonly fieldId?: string;
      readonly value?: string | number | boolean;
    };

export type SandboxDeclarativeViewProps = {
  readonly node: SandboxUiNode;
  readonly packageId: PackageId;
  readonly onAction?: (event: SandboxViewActionEvent) => void;
};

const ICON_MAP: Record<SandboxIconName, Component<{ class?: string }>> = {
  'arrow-right': ArrowRightIcon,
  bell: BellIcon,
  bug: BugIcon,
  calendar: CalendarIcon,
  'caret-down': CaretDownIcon,
  'caret-right': CaretRightIcon,
  check: CheckIcon,
  'check-circle': CheckCircleIcon,
  clock: ClockIcon,
  code: CodeIcon,
  copy: CopyIcon,
  database: DatabaseIcon,
  download: DownloadIcon,
  file: FileIcon,
  folder: FolderIcon,
  gear: GearIcon,
  'git-branch': GitBranchIcon,
  globe: GlobeIcon,
  info: InfoIcon,
  lightning: LightningIcon,
  link: LinkIcon,
  lock: LockIcon,
  minus: MinusIcon,
  pause: PauseIcon,
  play: PlayIcon,
  plus: PlusIcon,
  sparkle: SparkleIcon,
  star: StarIcon,
  stop: StopIcon,
  terminal: TerminalIcon,
  trash: TrashIcon,
  upload: UploadIcon,
  user: UserIcon,
  users: UsersIcon,
  warning: WarningIcon,
  'warning-circle': WarningCircleIcon,
  x: XIcon,
  'x-circle': XCircleIcon,
};

function badgeVariantForTone(tone: SandboxUiTone | undefined): BadgeVariant {
  switch (tone) {
    case 'accent':
      return 'accent';
    case 'positive':
      return 'success';
    case 'warning':
    case 'danger':
      return 'outline';
    default:
      return 'secondary';
  }
}

function toneTextClass(tone: SandboxUiTone | undefined): string {
  switch (tone) {
    case 'accent':
      return 'text-accent';
    case 'positive':
      return 'text-success';
    case 'danger':
      return 'text-failure';
    case 'warning':
      return 'text-ink-muted';
    default:
      return 'text-ink';
  }
}

function gapClass(gap: 'xs' | 'sm' | 'md' | undefined): string {
  switch (gap) {
    case 'xs':
      return 'gap-1';
    case 'md':
      return 'gap-3';
    default:
      return 'gap-2';
  }
}

function alignClass(
  align: 'start' | 'center' | 'end' | 'stretch' | undefined
): string {
  switch (align) {
    case 'start':
      return 'items-start';
    case 'end':
      return 'items-end';
    case 'stretch':
      return 'items-stretch';
    default:
      return 'items-center';
  }
}

function justifyClass(
  justify: 'start' | 'center' | 'end' | 'between' | undefined
): string {
  switch (justify) {
    case 'center':
      return 'justify-center';
    case 'end':
      return 'justify-end';
    case 'between':
      return 'justify-between';
    default:
      return 'justify-start';
  }
}

function gridColumnsClass(columns: 1 | 2 | 3 | 4 | undefined): string {
  switch (columns) {
    case 1:
      return 'grid-cols-1';
    case 3:
      return 'grid-cols-1 sm:grid-cols-3';
    case 4:
      return 'grid-cols-2 sm:grid-cols-4';
    default:
      return 'grid-cols-1 sm:grid-cols-2';
  }
}

function calloutBorderClass(tone: SandboxUiTone | undefined): string {
  switch (tone) {
    case 'accent':
      return 'border-l-2 border-l-accent';
    case 'positive':
      return 'border-l-2 border-l-success';
    case 'danger':
      return 'border-l-2 border-l-failure';
    case 'warning':
      return 'border-l-2 border-l-border-primary';
    default:
      return 'border-l-2 border-l-edge-muted';
  }
}

function iconSizeClass(size: 'xs' | 'sm' | 'md' | 'lg' | undefined): string {
  switch (size) {
    case 'xs':
      return 'size-3';
    case 'md':
      return 'size-5';
    case 'lg':
      return 'size-6';
    default:
      return 'size-4';
  }
}

function stepBadgeVariant(status: SandboxStepStatus): BadgeVariant {
  switch (status) {
    case 'done':
      return 'success';
    case 'current':
      return 'accent';
    case 'blocked':
      return 'outline';
    default:
      return 'secondary';
  }
}

function toQueryChartData(
  node: Extract<SandboxUiNode, { kind: 'chart' }>
): QueryChartData {
  const categories: string[] = [];
  const seen = new Set<string>();
  const points: QueryChartData['points'] = [];
  const seriesNames = node.series.map((s) => s.name);
  let allNumericX = true;

  for (const series of node.series) {
    for (const point of series.points) {
      if (typeof point.x !== 'number') allNumericX = false;
      const label = String(point.x);
      if (!seen.has(label)) {
        seen.add(label);
        categories.push(label);
      }
      points.push({
        x: point.x,
        label,
        series: series.name,
        value: point.y,
        tip: `${series.name}: ${point.y === null ? '-' : String(point.y)} (${label})`,
      });
    }
  }

  return {
    mark: node.mark,
    config: {
      x: node.xLabel,
      y: seriesNames,
      title: node.title,
      stack: node.stack,
    },
    stack: Boolean(node.stack && (node.mark === 'bar' || node.mark === 'area')),
    title: node.title,
    scale: allNumericX && points.length > 0 ? 'number' : 'category',
    categories,
    series: seriesNames,
    points,
    omitted: 0,
  };
}

type MarkdownInline =
  | { kind: 'text'; text: string }
  | { kind: 'bold'; text: string }
  | { kind: 'italic'; text: string }
  | { kind: 'code'; text: string }
  | { kind: 'link'; label: string; href: string };

function parseInlineMarkdown(text: string): MarkdownInline[] {
  const tokens: MarkdownInline[] = [];
  const pattern = /(\[[^\]]+\]\([^)]+\)|\*\*[^*]+\*\*|`[^`]+`|\*[^*]+\*)/g;
  let lastIndex = 0;
  for (const match of text.matchAll(pattern)) {
    const idx = match.index ?? 0;
    if (idx > lastIndex) {
      tokens.push({ kind: 'text', text: text.slice(lastIndex, idx) });
    }
    const raw = match[0];
    if (raw.startsWith('[')) {
      const sep = raw.indexOf('](');
      const label = raw.slice(1, sep);
      const href = raw.slice(sep + 2, -1);
      if (isSafeSandboxLinkHref(href)) {
        tokens.push({ kind: 'link', label, href });
      } else {
        tokens.push({ kind: 'text', text: label });
      }
    } else if (raw.startsWith('**')) {
      tokens.push({ kind: 'bold', text: raw.slice(2, -2) });
    } else if (raw.startsWith('`')) {
      tokens.push({ kind: 'code', text: raw.slice(1, -1) });
    } else if (raw.startsWith('*')) {
      tokens.push({ kind: 'italic', text: raw.slice(1, -1) });
    }
    lastIndex = idx + raw.length;
  }
  if (lastIndex < text.length) {
    tokens.push({ kind: 'text', text: text.slice(lastIndex) });
  }
  return tokens;
}

type MarkdownBlock =
  | { kind: 'heading'; level: 1 | 2 | 3; text: string }
  | { kind: 'quote'; text: string }
  | { kind: 'list'; ordered: boolean; items: string[] }
  | { kind: 'code'; text: string }
  | { kind: 'paragraph'; text: string };

function parseMarkdownBlocks(source: string): MarkdownBlock[] {
  const lines = source.split('\n');
  const blocks: MarkdownBlock[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i] ?? '';
    const trimmed = line.trim();
    if (!trimmed) {
      i += 1;
      continue;
    }
    if (trimmed.startsWith('```')) {
      const codeLines: string[] = [];
      i += 1;
      while (i < lines.length && !(lines[i] ?? '').trim().startsWith('```')) {
        codeLines.push(lines[i] ?? '');
        i += 1;
      }
      i += 1;
      blocks.push({ kind: 'code', text: codeLines.join('\n') });
      continue;
    }
    if (trimmed.startsWith('### ')) {
      blocks.push({ kind: 'heading', level: 3, text: trimmed.slice(4) });
      i += 1;
      continue;
    }
    if (trimmed.startsWith('## ')) {
      blocks.push({ kind: 'heading', level: 2, text: trimmed.slice(3) });
      i += 1;
      continue;
    }
    if (trimmed.startsWith('# ')) {
      blocks.push({ kind: 'heading', level: 1, text: trimmed.slice(2) });
      i += 1;
      continue;
    }
    if (trimmed.startsWith('> ')) {
      const quoteLines: string[] = [];
      while (i < lines.length && (lines[i] ?? '').trim().startsWith('> ')) {
        quoteLines.push((lines[i] ?? '').trim().slice(2));
        i += 1;
      }
      blocks.push({ kind: 'quote', text: quoteLines.join(' ') });
      continue;
    }
    if (/^[-*]\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^[-*]\s+/.test((lines[i] ?? '').trim())) {
        items.push((lines[i] ?? '').trim().replace(/^[-*]\s+/, ''));
        i += 1;
      }
      blocks.push({ kind: 'list', ordered: false, items });
      continue;
    }
    if (/^\d+\.\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^\d+\.\s+/.test((lines[i] ?? '').trim())) {
        items.push((lines[i] ?? '').trim().replace(/^\d+\.\s+/, ''));
        i += 1;
      }
      blocks.push({ kind: 'list', ordered: true, items });
      continue;
    }
    const paraLines: string[] = [];
    while (i < lines.length) {
      const next = (lines[i] ?? '').trim();
      if (
        !next ||
        next.startsWith('#') ||
        next.startsWith('> ') ||
        next.startsWith('```') ||
        /^[-*]\s+/.test(next) ||
        /^\d+\.\s+/.test(next)
      ) {
        break;
      }
      paraLines.push(next);
      i += 1;
    }
    blocks.push({ kind: 'paragraph', text: paraLines.join(' ') });
  }
  return blocks;
}

function InlineMarkdownText(props: { text: string }): JSX.Element {
  const tokens = createMemo(() => parseInlineMarkdown(props.text));
  return (
    <For each={tokens()}>
      {(token) => (
        <Switch>
          <Match when={token.kind === 'text'}>
            {token.kind === 'text' ? token.text : ''}
          </Match>
          <Match when={token.kind === 'bold'}>
            <strong class="font-semibold">
              {token.kind === 'bold' ? token.text : ''}
            </strong>
          </Match>
          <Match when={token.kind === 'italic'}>
            <em>{token.kind === 'italic' ? token.text : ''}</em>
          </Match>
          <Match when={token.kind === 'code'}>
            <code class="rounded bg-surface px-1 py-0.5 font-mono text-xs text-ink">
              {token.kind === 'code' ? token.text : ''}
            </code>
          </Match>
          <Match when={token.kind === 'link' ? token : undefined}>
            {(link) => (
              <a
                href={
                  link().kind === 'link'
                    ? (link() as { href: string }).href
                    : ''
                }
                target="_blank"
                rel="noopener noreferrer"
                class="text-link underline underline-offset-4"
              >
                {link().kind === 'link'
                  ? (link() as { label: string }).label
                  : ''}
              </a>
            )}
          </Match>
        </Switch>
      )}
    </For>
  );
}

function SandboxTabsNodeView(props: {
  node: Extract<SandboxUiNode, { kind: 'tabs' }>;
  packageId: PackageId;
  onAction?: (event: SandboxViewActionEvent) => void;
}): JSX.Element {
  const [activeId, setActiveId] = createSignal(
    props.node.activeId ?? props.node.items[0]?.id ?? ''
  );
  createEffect(() => {
    const valid = props.node.items.some((item) => item.id === activeId());
    if (!valid) {
      setActiveId(props.node.activeId ?? props.node.items[0]?.id ?? '');
    }
  });
  const activeTab = createMemo(
    () =>
      props.node.items.find((item) => item.id === activeId()) ??
      props.node.items[0]
  );
  return (
    <div
      data-sandbox-node="tabs"
      data-extension={props.packageId}
      class="flex flex-col gap-2"
    >
      <Tabs
        aria-label={props.node.label}
        size="sm"
        value={activeId()}
        onChange={(next) => setActiveId(next)}
        options={props.node.items.map((item) => ({
          value: item.id,
          label: item.label,
          ...(item.badge ? { count: item.badge } : {}),
        }))}
      />
      <Show when={activeTab()}>
        {(tab) => (
          <SandboxDeclarativeView
            node={tab().content}
            packageId={props.packageId}
            onAction={props.onAction}
          />
        )}
      </Show>
    </div>
  );
}

function SandboxInputNodeView(props: {
  node: Extract<SandboxUiNode, { kind: 'input' }>;
  packageId: PackageId;
  onAction?: (event: SandboxViewActionEvent) => void;
}): JSX.Element {
  const [value, setValue] = createSignal(props.node.value ?? '');
  createEffect(() => {
    if (props.node.value !== undefined) setValue(props.node.value);
  });
  return (
    <div
      data-sandbox-node="input"
      data-extension={props.packageId}
      class="flex flex-col gap-1"
    >
      <Show when={props.node.label}>
        {(label) => <span class="text-xs text-ink-muted">{label()}</span>}
      </Show>
      <Input
        size="sm"
        value={value()}
        placeholder={props.node.placeholder}
        disabled={props.node.disabled}
        aria-label={props.node.label ?? props.node.fieldId}
        onInput={(event) => {
          const next = event.currentTarget.value;
          setValue(next);
          if (props.node.actionId) {
            props.onAction?.({
              kind: 'action',
              actionId: props.node.actionId,
              fieldId: props.node.fieldId,
              value: next,
            });
          }
        }}
      />
    </div>
  );
}

function SandboxSelectNodeView(props: {
  node: Extract<SandboxUiNode, { kind: 'select' }>;
  packageId: PackageId;
  onAction?: (event: SandboxViewActionEvent) => void;
}): JSX.Element {
  const [selected, setSelected] = createSignal<string | undefined>(
    props.node.value
  );
  createEffect(() => {
    if (props.node.value !== undefined) setSelected(props.node.value);
  });
  const selectedOption = createMemo(() =>
    props.node.options.find((opt) => opt.value === selected())
  );
  return (
    <div
      data-sandbox-node="select"
      data-extension={props.packageId}
      class="flex flex-col gap-1"
    >
      <Show when={props.node.label}>
        {(label) => <span class="text-xs text-ink-muted">{label()}</span>}
      </Show>
      <Select<SandboxSelectOption>
        options={[...props.node.options]}
        optionValue="value"
        optionTextValue="label"
        value={selectedOption()}
        placeholder={props.node.placeholder}
        disabled={props.node.disabled}
        aria-label={props.node.label ?? props.node.fieldId}
        onChange={(opt) => {
          const next = opt?.value;
          setSelected(next);
          if (props.node.actionId && next !== undefined) {
            props.onAction?.({
              kind: 'action',
              actionId: props.node.actionId,
              fieldId: props.node.fieldId,
              value: next,
            });
          }
        }}
      >
        <Select.Trigger>
          <Select.Value<SandboxSelectOption>>
            {(state) => state.selectedOption().label}
          </Select.Value>
          <Select.Icon />
        </Select.Trigger>
        <Select.Content>
          <Select.Listbox />
        </Select.Content>
      </Select>
    </div>
  );
}

function SandboxToggleNodeView(props: {
  node: Extract<SandboxUiNode, { kind: 'toggle' }>;
  packageId: PackageId;
  onAction?: (event: SandboxViewActionEvent) => void;
}): JSX.Element {
  const [checked, setChecked] = createSignal(props.node.checked);
  createEffect(() => {
    setChecked(props.node.checked);
  });
  return (
    <div data-sandbox-node="toggle" data-extension={props.packageId}>
      <ToggleSwitch
        size="sm"
        label={props.node.label}
        checked={checked()}
        disabled={props.node.disabled}
        onChange={(next) => {
          setChecked(next);
          if (props.node.actionId) {
            props.onAction?.({
              kind: 'action',
              actionId: props.node.actionId,
              fieldId: props.node.fieldId,
              value: next,
            });
          }
        }}
      />
    </div>
  );
}

function SandboxSliderNodeView(props: {
  node: Extract<SandboxUiNode, { kind: 'slider' }>;
  packageId: PackageId;
  onAction?: (event: SandboxViewActionEvent) => void;
}): JSX.Element {
  const [value, setValue] = createSignal(props.node.value);
  createEffect(() => {
    setValue(props.node.value);
  });
  return (
    <div data-sandbox-node="slider" data-extension={props.packageId}>
      <Slider.Root
        value={[value()]}
        minValue={props.node.min ?? 0}
        maxValue={props.node.max ?? 100}
        step={props.node.step ?? 1}
        disabled={props.node.disabled}
        onChange={(values) => {
          const next = values[0];
          if (next === undefined) return;
          setValue(next);
          if (props.node.actionId) {
            props.onAction?.({
              kind: 'action',
              actionId: props.node.actionId,
              fieldId: props.node.fieldId,
              value: next,
            });
          }
        }}
      >
        <div class="flex items-center justify-between gap-2 text-xs">
          <Slider.Label class="text-ink-muted">{props.node.label}</Slider.Label>
          <Slider.ValueLabel class="tabular-nums text-ink" />
        </div>
        <Slider.Track>
          <Slider.Fill />
          <Slider.Thumb>
            <Slider.Input />
          </Slider.Thumb>
        </Slider.Track>
      </Slider.Root>
    </div>
  );
}

/**
 * Pure presentational Solid renderer for validated `SandboxUiNode` trees
 * produced by isolated Web Worker extensions. Never injects raw HTML or
 * worker-supplied CSS strings.
 */
export function SandboxDeclarativeView(
  props: SandboxDeclarativeViewProps
): JSX.Element {
  return (
    <Switch>
      <Match when={props.node.kind === 'empty'}>{null}</Match>
      <Match
        when={
          props.node.kind === 'text'
            ? (props.node as Extract<SandboxUiNode, { kind: 'text' }>)
            : undefined
        }
      >
        {(node) => (
          <Show
            when={node().mono}
            fallback={
              <span
                data-sandbox-node="text"
                data-extension={props.packageId}
                class={cn('text-sm', toneTextClass(node().tone))}
              >
                {node().text}
              </span>
            }
          >
            <code
              data-sandbox-node="text"
              data-extension={props.packageId}
              class="rounded bg-surface px-1 py-0.5 font-mono text-xs text-ink"
            >
              {node().text}
            </code>
          </Show>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'badge'
            ? (props.node as Extract<SandboxUiNode, { kind: 'badge' }>)
            : undefined
        }
      >
        {(node) => (
          <Badge
            size="sm"
            variant={badgeVariantForTone(node().tone)}
            data-sandbox-node="badge"
            data-extension={props.packageId}
          >
            {node().label}
          </Badge>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'stack'
            ? (props.node as Extract<SandboxUiNode, { kind: 'stack' }>)
            : undefined
        }
      >
        {(node) => (
          <div
            data-sandbox-node="stack"
            data-extension={props.packageId}
            class={cn(
              'flex',
              node().direction === 'row'
                ? 'flex-wrap items-center'
                : 'flex-col',
              gapClass(node().gap)
            )}
          >
            <For each={node().children}>
              {(child) => (
                <SandboxDeclarativeView
                  node={child}
                  packageId={props.packageId}
                  onAction={props.onAction}
                />
              )}
            </For>
          </div>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'row'
            ? (props.node as Extract<SandboxUiNode, { kind: 'row' }>)
            : undefined
        }
      >
        {(node) => (
          <div
            data-sandbox-node="row"
            data-extension={props.packageId}
            class={cn(
              'flex flex-row',
              node().wrap !== false && 'flex-wrap',
              gapClass(node().gap),
              alignClass(node().align),
              justifyClass(node().justify)
            )}
          >
            <For each={node().children}>
              {(child) => (
                <SandboxDeclarativeView
                  node={child}
                  packageId={props.packageId}
                  onAction={props.onAction}
                />
              )}
            </For>
          </div>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'grid'
            ? (props.node as Extract<SandboxUiNode, { kind: 'grid' }>)
            : undefined
        }
      >
        {(node) => (
          <div
            data-sandbox-node="grid"
            data-extension={props.packageId}
            class={cn(
              'grid',
              gridColumnsClass(node().columns),
              gapClass(node().gap)
            )}
          >
            <For each={node().children}>
              {(child) => (
                <SandboxDeclarativeView
                  node={child}
                  packageId={props.packageId}
                  onAction={props.onAction}
                />
              )}
            </For>
          </div>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'card'
            ? (props.node as Extract<SandboxUiNode, { kind: 'card' }>)
            : undefined
        }
      >
        {(node) => (
          <Card variant="outlined" data-sandbox-node="card">
            <Show when={node().title || node().subtitle}>
              <Card.Header>
                <Show when={node().title}>
                  {(title) => (
                    <p class="text-sm font-medium text-ink">{title()}</p>
                  )}
                </Show>
                <Show when={node().subtitle}>
                  {(subtitle) => (
                    <p class="text-xs text-ink-muted">{subtitle()}</p>
                  )}
                </Show>
              </Card.Header>
            </Show>
            <Card.Body>
              <div class="flex flex-col gap-2">
                <For each={node().children}>
                  {(child) => (
                    <SandboxDeclarativeView
                      node={child}
                      packageId={props.packageId}
                      onAction={props.onAction}
                    />
                  )}
                </For>
              </div>
            </Card.Body>
          </Card>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'keyValue'
            ? (props.node as Extract<SandboxUiNode, { kind: 'keyValue' }>)
            : undefined
        }
      >
        {(node) => (
          <dl
            data-sandbox-node="keyValue"
            data-extension={props.packageId}
            class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-sm"
          >
            <For each={node().items}>
              {(item) => (
                <>
                  <dt class="text-ink-muted">{item.label}</dt>
                  <dd class="min-w-0 truncate text-ink">{item.value}</dd>
                </>
              )}
            </For>
          </dl>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'link' && isSafeSandboxLinkHref(props.node.href)
            ? (props.node as Extract<SandboxUiNode, { kind: 'link' }>)
            : undefined
        }
      >
        {(node) => (
          <a
            data-sandbox-node="link"
            data-extension={props.packageId}
            href={node().href}
            target="_blank"
            rel="noopener noreferrer"
            class="text-sm text-link underline underline-offset-4"
          >
            {node().label}
          </a>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'button'
            ? (props.node as Extract<SandboxUiNode, { kind: 'button' }>)
            : undefined
        }
      >
        {(node) => (
          <Button
            size="sm"
            variant="secondary"
            disabled={node().disabled}
            data-sandbox-node="button"
            data-extension={props.packageId}
            onClick={() => {
              const current = node();
              if (current.commandId) {
                props.onAction?.({
                  kind: 'command',
                  commandId: current.commandId,
                });
              } else if (current.actionId) {
                props.onAction?.({
                  kind: 'action',
                  actionId: current.actionId,
                });
              }
            }}
          >
            {node().label}
          </Button>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'tabs'
            ? (props.node as Extract<SandboxUiNode, { kind: 'tabs' }>)
            : undefined
        }
      >
        {(node) => (
          <SandboxTabsNodeView
            node={node()}
            packageId={props.packageId}
            onAction={props.onAction}
          />
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'table'
            ? (props.node as Extract<SandboxUiNode, { kind: 'table' }>)
            : undefined
        }
      >
        {(node) => (
          <div
            data-sandbox-node="table"
            data-extension={props.packageId}
            class="w-full overflow-x-auto rounded-lg border border-edge-muted"
          >
            <table class="w-full border-collapse text-left text-xs">
              <Show when={node().caption}>
                {(caption) => (
                  <caption class="border-b border-edge-muted bg-surface px-3 py-2 text-left font-medium text-ink">
                    {caption()}
                  </caption>
                )}
              </Show>
              <thead class="bg-surface text-ink-muted">
                <tr>
                  <For each={node().columns}>
                    {(col) => (
                      <th
                        class={cn(
                          'border-b border-edge-muted px-3 py-2 font-medium',
                          col.align === 'right' && 'text-right',
                          col.align === 'center' && 'text-center'
                        )}
                      >
                        {col.label}
                      </th>
                    )}
                  </For>
                </tr>
              </thead>
              <tbody>
                <For each={node().rows}>
                  {(row) => (
                    <tr class="border-b border-edge-muted last:border-b-0">
                      <For each={node().columns}>
                        {(col) => (
                          <td
                            class={cn(
                              'px-3 py-2 text-ink tabular-nums',
                              col.align === 'right' && 'text-right',
                              col.align === 'center' && 'text-center'
                            )}
                          >
                            {row[col.key] === null || row[col.key] === undefined
                              ? '-'
                              : String(row[col.key])}
                          </td>
                        )}
                      </For>
                    </tr>
                  )}
                </For>
              </tbody>
            </table>
          </div>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'metric'
            ? (props.node as Extract<SandboxUiNode, { kind: 'metric' }>)
            : undefined
        }
      >
        {(node) => (
          <Surface
            data-sandbox-node="metric"
            data-extension={props.packageId}
            class="flex flex-col gap-1 rounded-lg border border-edge-muted p-3"
          >
            <span class="text-xs text-ink-muted">{node().label}</span>
            <div class="flex items-baseline gap-2">
              <span
                class={cn(
                  'text-lg font-semibold tabular-nums',
                  toneTextClass(node().tone)
                )}
              >
                {node().value}
              </span>
              <Show when={node().delta}>
                {(delta) => (
                  <Badge size="xs" variant={badgeVariantForTone(node().tone)}>
                    {delta()}
                  </Badge>
                )}
              </Show>
            </div>
            <Show when={node().note}>
              {(note) => <span class="text-xs text-ink-muted">{note()}</span>}
            </Show>
          </Surface>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'progress'
            ? (props.node as Extract<SandboxUiNode, { kind: 'progress' }>)
            : undefined
        }
      >
        {(node) => {
          const max = () => node().max ?? 100;
          const pct = () =>
            max() > 0
              ? Math.round(Math.max(0, Math.min(1, node().value / max())) * 100)
              : 0;
          const displayLabel = () =>
            node().showPercent === false
              ? node().label
              : `${node().label} (${pct()}%)`;
          return (
            <div
              data-sandbox-node="progress"
              data-extension={props.packageId}
              class="flex items-center gap-2"
            >
              <ProgressPill
                value={node().value}
                max={max()}
                label={displayLabel()}
                size="sm"
              />
            </div>
          );
        }}
      </Match>
      <Match
        when={
          props.node.kind === 'gauge'
            ? (props.node as Extract<SandboxUiNode, { kind: 'gauge' }>)
            : undefined
        }
      >
        {(node) => {
          const minVal = () => node().min ?? 0;
          const maxVal = () => node().max ?? 100;
          const fraction = () => {
            const span = maxVal() - minVal();
            if (span <= 0) return 0;
            return Math.max(0, Math.min(1, (node().value - minVal()) / span));
          };
          return (
            <Surface
              data-sandbox-node="gauge"
              data-extension={props.packageId}
              class="flex items-center gap-3 rounded-lg border border-edge-muted p-3"
            >
              <ProgressRing size="lg" fraction={fraction()} />
              <div class="flex flex-col gap-0.5">
                <span class="text-xs text-ink-muted">{node().label}</span>
                <span
                  class={cn(
                    'text-base font-semibold tabular-nums',
                    toneTextClass(node().tone)
                  )}
                >
                  {node().value}
                  {node().unit ? ` ${node().unit}` : ''}
                </span>
              </div>
            </Surface>
          );
        }}
      </Match>
      <Match
        when={
          props.node.kind === 'chart'
            ? (props.node as Extract<SandboxUiNode, { kind: 'chart' }>)
            : undefined
        }
      >
        {(node) => (
          <div data-sandbox-node="chart" data-extension={props.packageId}>
            <QueryChart data={toQueryChartData(node())} />
          </div>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'code'
            ? (props.node as Extract<SandboxUiNode, { kind: 'code' }>)
            : undefined
        }
      >
        {(node) => (
          <figure
            data-sandbox-node="code"
            data-extension={props.packageId}
            class="overflow-hidden rounded-lg border border-edge-muted bg-surface"
          >
            <Show when={node().filename || node().language}>
              <figcaption class="flex items-center justify-between gap-2 border-b border-edge-muted px-3 py-1.5 text-xs text-ink-muted">
                <span class="truncate font-mono">
                  {node().filename ?? node().language}
                </span>
                <Show when={node().filename && node().language}>
                  <Badge size="xs" variant="secondary">
                    {node().language}
                  </Badge>
                </Show>
              </figcaption>
            </Show>
            <pre
              class={cn(
                'overflow-x-auto p-3 font-mono text-xs text-ink',
                node().wrap && 'whitespace-pre-wrap break-words'
              )}
            >
              <code>{node().code}</code>
            </pre>
          </figure>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'diff'
            ? (props.node as Extract<SandboxUiNode, { kind: 'diff' }>)
            : undefined
        }
      >
        {(node) => (
          <div data-sandbox-node="diff" data-extension={props.packageId}>
            <DiffView.Root
              patch={node().patch}
              diffStyle={node().diffStyle ?? 'unified'}
              files={node().files.map((file) => ({
                path: file.path,
                previousPath: file.previousPath,
                kind: file.kind,
                additions: file.additions,
                deletions: file.deletions,
                binary: Boolean(file.binary),
                patchOmitted: Boolean(file.patchOmitted),
              }))}
            >
              <DiffView.Stack />
            </DiffView.Root>
          </div>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'list'
            ? (props.node as Extract<SandboxUiNode, { kind: 'list' }>)
            : undefined
        }
      >
        {(node) => (
          <Dynamic
            component={node().ordered ? 'ol' : 'ul'}
            data-sandbox-node="list"
            data-extension={props.packageId}
            class={cn(
              'flex flex-col gap-1.5 text-sm',
              node().ordered ? 'list-decimal pl-5' : 'list-none pl-0'
            )}
          >
            <For each={node().items}>
              {(item) => (
                <li class="flex items-start justify-between gap-2 rounded-md border border-edge-muted px-2.5 py-2">
                  <div class="flex min-w-0 flex-col gap-0.5">
                    <span class={cn('font-medium', toneTextClass(item.tone))}>
                      {item.title}
                    </span>
                    <Show when={item.detail}>
                      {(detail) => (
                        <span class="text-xs text-ink-muted">{detail()}</span>
                      )}
                    </Show>
                  </div>
                  <div class="flex shrink-0 items-center gap-1.5">
                    <Show when={item.badge}>
                      {(badge) => (
                        <Badge
                          size="xs"
                          variant={badgeVariantForTone(item.tone)}
                        >
                          {badge()}
                        </Badge>
                      )}
                    </Show>
                    <Show when={item.actionId || item.commandId}>
                      <Button
                        size="xs"
                        variant="ghost"
                        onClick={() => {
                          if (item.commandId) {
                            props.onAction?.({
                              kind: 'command',
                              commandId: item.commandId,
                            });
                          } else if (item.actionId) {
                            props.onAction?.({
                              kind: 'action',
                              actionId: item.actionId,
                              fieldId: item.id,
                            });
                          }
                        }}
                      >
                        {item.badge ?? 'Open'}
                      </Button>
                    </Show>
                  </div>
                </li>
              )}
            </For>
          </Dynamic>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'input'
            ? (props.node as Extract<SandboxUiNode, { kind: 'input' }>)
            : undefined
        }
      >
        {(node) => (
          <SandboxInputNodeView
            node={node()}
            packageId={props.packageId}
            onAction={props.onAction}
          />
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'select'
            ? (props.node as Extract<SandboxUiNode, { kind: 'select' }>)
            : undefined
        }
      >
        {(node) => (
          <SandboxSelectNodeView
            node={node()}
            packageId={props.packageId}
            onAction={props.onAction}
          />
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'toggle'
            ? (props.node as Extract<SandboxUiNode, { kind: 'toggle' }>)
            : undefined
        }
      >
        {(node) => (
          <SandboxToggleNodeView
            node={node()}
            packageId={props.packageId}
            onAction={props.onAction}
          />
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'slider'
            ? (props.node as Extract<SandboxUiNode, { kind: 'slider' }>)
            : undefined
        }
      >
        {(node) => (
          <SandboxSliderNodeView
            node={node()}
            packageId={props.packageId}
            onAction={props.onAction}
          />
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'callout'
            ? (props.node as Extract<SandboxUiNode, { kind: 'callout' }>)
            : undefined
        }
      >
        {(node) => (
          <Card
            variant="filled"
            data-sandbox-node="callout"
            class={calloutBorderClass(node().tone)}
          >
            <Card.Body class="flex flex-col gap-1">
              <Show when={node().title}>
                {(title) => (
                  <p
                    class={cn(
                      'text-sm font-medium',
                      toneTextClass(node().tone)
                    )}
                  >
                    {title()}
                  </p>
                )}
              </Show>
              <p class="text-xs text-ink-muted">{node().text}</p>
            </Card.Body>
          </Card>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'divider'
            ? (props.node as Extract<SandboxUiNode, { kind: 'divider' }>)
            : undefined
        }
      >
        {(node) => (
          <Show
            when={node().label}
            fallback={
              <hr
                data-sandbox-node="divider"
                data-extension={props.packageId}
                class="border-0 border-t border-edge-muted"
              />
            }
          >
            {(label) => (
              <div
                data-sandbox-node="divider"
                data-extension={props.packageId}
                class="flex items-center gap-2 text-xs text-ink-muted"
              >
                <span class="h-px flex-1 bg-edge-muted" />
                <span>{label()}</span>
                <span class="h-px flex-1 bg-edge-muted" />
              </div>
            )}
          </Show>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'details'
            ? (props.node as Extract<SandboxUiNode, { kind: 'details' }>)
            : undefined
        }
      >
        {(node) => (
          <details
            data-sandbox-node="details"
            data-extension={props.packageId}
            open={node().defaultOpen}
            class="rounded-lg border border-edge-muted px-3 py-2"
          >
            <summary class="text-sm font-medium text-ink">
              {node().summary}
            </summary>
            <div class="mt-2 flex flex-col gap-2">
              <For each={node().children}>
                {(child) => (
                  <SandboxDeclarativeView
                    node={child}
                    packageId={props.packageId}
                    onAction={props.onAction}
                  />
                )}
              </For>
            </div>
          </details>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'steps'
            ? (props.node as Extract<SandboxUiNode, { kind: 'steps' }>)
            : undefined
        }
      >
        {(node) => (
          <ol
            data-sandbox-node="steps"
            data-extension={props.packageId}
            class="flex flex-col gap-2"
          >
            <For each={node().items}>
              {(item, index) => (
                <li class="flex items-start gap-2.5">
                  <span class="mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-full border border-edge-muted bg-surface text-xs font-medium text-ink tabular-nums">
                    {index() + 1}
                  </span>
                  <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                    <div class="flex items-center gap-2">
                      <span class="text-sm font-medium text-ink">
                        {item.title}
                      </span>
                      <Badge size="xs" variant={stepBadgeVariant(item.status)}>
                        {item.status}
                      </Badge>
                    </div>
                    <Show when={item.detail}>
                      {(detail) => (
                        <span class="text-xs text-ink-muted">{detail()}</span>
                      )}
                    </Show>
                  </div>
                </li>
              )}
            </For>
          </ol>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'timeline'
            ? (props.node as Extract<SandboxUiNode, { kind: 'timeline' }>)
            : undefined
        }
      >
        {(node) => (
          <ol
            data-sandbox-node="timeline"
            data-extension={props.packageId}
            class="flex flex-col gap-2 border-l border-edge-muted pl-3"
          >
            <For each={node().items}>
              {(item) => (
                <li class="flex flex-col gap-0.5">
                  <div class="flex items-center gap-2">
                    <span class="font-mono text-xs text-ink-muted tabular-nums">
                      {item.time}
                    </span>
                    <span
                      class={cn(
                        'text-sm font-medium',
                        toneTextClass(item.tone)
                      )}
                    >
                      {item.title}
                    </span>
                  </div>
                  <Show when={item.detail}>
                    {(detail) => (
                      <span class="text-xs text-ink-muted">{detail()}</span>
                    )}
                  </Show>
                </li>
              )}
            </For>
          </ol>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'markdown'
            ? (props.node as Extract<SandboxUiNode, { kind: 'markdown' }>)
            : undefined
        }
      >
        {(node) => {
          const blocks = createMemo(() => parseMarkdownBlocks(node().text));
          return (
            <div
              data-sandbox-node="markdown"
              data-extension={props.packageId}
              class="flex flex-col gap-2 text-sm text-ink"
            >
              <For each={blocks()}>
                {(block) => (
                  <Switch>
                    <Match when={block.kind === 'heading' ? block : undefined}>
                      {(h) => (
                        <Dynamic
                          component={
                            h().kind === 'heading'
                              ? `h${(h() as { level: 1 | 2 | 3 }).level}`
                              : 'h3'
                          }
                          class="font-semibold text-ink"
                        >
                          <InlineMarkdownText
                            text={
                              h().kind === 'heading'
                                ? (h() as { text: string }).text
                                : ''
                            }
                          />
                        </Dynamic>
                      )}
                    </Match>
                    <Match when={block.kind === 'quote' ? block : undefined}>
                      {(q) => (
                        <blockquote class="border-l-2 border-edge-muted pl-3 text-ink-muted">
                          <InlineMarkdownText
                            text={
                              q().kind === 'quote'
                                ? (q() as { text: string }).text
                                : ''
                            }
                          />
                        </blockquote>
                      )}
                    </Match>
                    <Match when={block.kind === 'code' ? block : undefined}>
                      {(c) => (
                        <pre class="overflow-x-auto rounded-md border border-edge-muted bg-surface p-2.5 font-mono text-xs text-ink">
                          <code>
                            {c().kind === 'code'
                              ? (c() as { text: string }).text
                              : ''}
                          </code>
                        </pre>
                      )}
                    </Match>
                    <Match when={block.kind === 'list' ? block : undefined}>
                      {(list) => (
                        <Dynamic
                          component={
                            list().kind === 'list' &&
                            (list() as { ordered: boolean }).ordered
                              ? 'ol'
                              : 'ul'
                          }
                          class={cn(
                            'flex flex-col gap-1 pl-5',
                            list().kind === 'list' &&
                              (list() as { ordered: boolean }).ordered
                              ? 'list-decimal'
                              : 'list-disc'
                          )}
                        >
                          <For
                            each={
                              list().kind === 'list'
                                ? (list() as { items: string[] }).items
                                : []
                            }
                          >
                            {(item) => (
                              <li>
                                <InlineMarkdownText text={item} />
                              </li>
                            )}
                          </For>
                        </Dynamic>
                      )}
                    </Match>
                    <Match
                      when={block.kind === 'paragraph' ? block : undefined}
                    >
                      {(p) => (
                        <p class="leading-relaxed">
                          <InlineMarkdownText
                            text={
                              p().kind === 'paragraph'
                                ? (p() as { text: string }).text
                                : ''
                            }
                          />
                        </p>
                      )}
                    </Match>
                  </Switch>
                )}
              </For>
            </div>
          );
        }}
      </Match>
      <Match
        when={
          props.node.kind === 'image' && isSafeSandboxLinkHref(props.node.src)
            ? (props.node as Extract<SandboxUiNode, { kind: 'image' }>)
            : undefined
        }
      >
        {(node) => (
          <figure
            data-sandbox-node="image"
            data-extension={props.packageId}
            class="flex flex-col gap-1 overflow-hidden rounded-lg border border-edge-muted"
          >
            <img
              src={node().src}
              alt={node().alt}
              loading="lazy"
              referrerPolicy="no-referrer"
              class={cn(
                'w-full object-cover',
                node().aspect === 'square' && 'aspect-square',
                node().aspect === 'video' && 'aspect-video'
              )}
            />
            <Show when={node().caption}>
              {(caption) => (
                <figcaption class="px-2.5 py-1.5 text-xs text-ink-muted">
                  {caption()}
                </figcaption>
              )}
            </Show>
          </figure>
        )}
      </Match>
      <Match
        when={
          props.node.kind === 'icon'
            ? (props.node as Extract<SandboxUiNode, { kind: 'icon' }>)
            : undefined
        }
      >
        {(node) => {
          const IconComponent = () => ICON_MAP[node().name];
          return (
            <span
              data-sandbox-node="icon"
              data-extension={props.packageId}
              class={cn(
                'inline-flex shrink-0 items-center justify-center',
                toneTextClass(node().tone)
              )}
              role={node().label ? 'img' : undefined}
              aria-label={node().label}
              aria-hidden={node().label ? undefined : true}
            >
              <Dynamic
                component={IconComponent()}
                class={iconSizeClass(node().size)}
              />
            </span>
          );
        }}
      </Match>
    </Switch>
  );
}

type RemoteViewState =
  | { readonly status: 'loading' }
  | { readonly status: 'ready'; readonly node: SandboxUiNode }
  | { readonly status: 'failed'; readonly error: Error };

export type SandboxRemoteViewProps = {
  readonly packageId: PackageId;
  readonly request: () => SandboxRenderViewRequest;
  readonly fetchView: (
    request: SandboxRenderViewRequest,
    signal: AbortSignal
  ) => Promise<unknown>;
  readonly onAction?: (event: SandboxViewActionEvent) => Promise<void>;
};

export class SandboxUiContractError extends Error {
  readonly code = 'CONTRACT_VIOLATION' as const;
}

/**
 * Stateful host wrapper that fetches a declarative UI tree from a sandboxed
 * worker over `renderSlotView`, validates the structure, cancels stale requests
 * on unmount, and surfaces errors to the surrounding `<ExtensionBoundary>`.
 */
export function SandboxRemoteView(props: SandboxRemoteViewProps): JSX.Element {
  const [state, setState] = createSignal<RemoteViewState>({
    status: 'loading',
  });
  let generation = 0;

  createEffect(
    on(
      () => props.request(),
      (request) => {
        const currentGen = ++generation;
        const controller = new AbortController();
        onCleanup(() => {
          controller.abort();
        });

        const load = async () => {
          try {
            const raw = await props.fetchView(request, controller.signal);
            if (currentGen !== generation || controller.signal.aborted) return;
            const validated = validateSandboxUiNode(raw);
            if (!validated.ok) {
              setState({
                status: 'failed',
                error: new SandboxUiContractError(validated.reason),
              });
              return;
            }
            setState({ status: 'ready', node: validated.node });
          } catch (error) {
            if (currentGen !== generation || controller.signal.aborted) return;
            setState({
              status: 'failed',
              error:
                error instanceof Error
                  ? error
                  : new Error('Sandbox view render failed'),
            });
          }
        };

        fireAndForget(load(), 'extension-host');
      }
    )
  );

  return (
    <>
      {(() => {
        const current = state();
        if (current.status === 'failed') {
          throw current.error;
        }
        if (current.status !== 'ready') return null;
        return (
          <SandboxDeclarativeView
            node={current.node}
            packageId={props.packageId}
            onAction={(event) => {
              if (!props.onAction) return;
              fireAndForget(props.onAction(event), 'extension-host');
            }}
          />
        );
      })()}
    </>
  );
}
