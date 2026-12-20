import { fireAndForget } from '@core/util/fireAndForget';
import { Badge, type BadgeVariant, Button, Card } from '@ui';
import {
  createEffect,
  createSignal,
  For,
  type JSX,
  Match,
  on,
  onCleanup,
  Show,
  Switch,
} from 'solid-js';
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
  | { readonly kind: 'action'; readonly actionId: string };

export type SandboxDeclarativeViewProps = {
  readonly node: SandboxUiNode;
  readonly packageId: PackageId;
  readonly onAction?: (event: SandboxViewActionEvent) => void;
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
                class={
                  node().tone === 'accent'
                    ? 'text-sm text-accent'
                    : node().tone === 'positive'
                      ? 'text-sm text-success'
                      : node().tone === 'danger'
                        ? 'text-sm text-failure'
                        : node().tone === 'warning'
                          ? 'text-sm text-ink-muted'
                          : 'text-sm text-ink'
                }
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
            class={
              node().direction === 'row'
                ? node().gap === 'xs'
                  ? 'flex flex-wrap items-center gap-1'
                  : node().gap === 'md'
                    ? 'flex flex-wrap items-center gap-3'
                    : 'flex flex-wrap items-center gap-2'
                : node().gap === 'xs'
                  ? 'flex flex-col gap-1'
                  : node().gap === 'md'
                    ? 'flex flex-col gap-3'
                    : 'flex flex-col gap-2'
            }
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
