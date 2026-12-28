import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import ArrowUpRightIcon from '@icon/system/regular/arrow-up-right.svg';
import ArrowsClockwiseIcon from '@icon/system/regular/arrows-clockwise.svg';
import CopyIcon from '@icon/system/regular/copy.svg';
import PlugsConnectedIcon from '@icon/system/regular/plugs-connected.svg';
import StopIcon from '@icon/system/regular/stop.svg';
import XIcon from '@icon/system/regular/x.svg';
import { Popover } from '@kobalte/core/popover';
import { Badge, Button, ConfirmDialog, CopyButton, MenuLayer } from '@ui';
import { createSignal, For, Match, Show, Switch } from 'solid-js';

export type LocalPortEntry = {
  readonly port: number;
  readonly process: string;
  readonly pid?: number;
  readonly url?: string;
  readonly protocol?: 'http' | 'https';
};

export type LocalPortsSource = {
  readonly list: () =>
    | Promise<readonly LocalPortEntry[]>
    | readonly LocalPortEntry[];
  readonly kill?: (entry: LocalPortEntry) => Promise<void> | void;
};

export type LocalPortsPopoverProps = {
  source?: LocalPortsSource;
  /** Initial controlled open state; omit for uncontrolled usage. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** Override opening a port URL; defaults to opening a safe new tab. */
  onOpenUrl?: (url: string, entry: LocalPortEntry) => void;
  /** Override copying a port URL; defaults to navigator.clipboard.writeText. */
  onCopyUrl?: (
    url: string,
    entry: LocalPortEntry
  ) => Promise<boolean | undefined> | boolean | undefined;
  /** Override killing a process; falls back to source.kill when present. */
  onKill?: (entry: LocalPortEntry) => Promise<void> | void;
  /** Optional trigger label when used inline inside banners. */
  label?: string;
};

type LoadState = 'idle' | 'loading' | 'ready' | 'error';

/** Return a safe http/https URL for a listening local port, or undefined if invalid. */
export function resolveLocalPortUrl(entry: LocalPortEntry): string | undefined {
  if (!Number.isInteger(entry.port) || entry.port < 1 || entry.port > 65535) {
    return undefined;
  }
  if (entry.url) {
    try {
      const parsed = new URL(entry.url);
      if (parsed.protocol === 'http:' || parsed.protocol === 'https:') {
        return parsed.toString();
      }
      return undefined;
    } catch {
      return undefined;
    }
  }
  const protocol = entry.protocol === 'https' ? 'https' : 'http';
  return `${protocol}://127.0.0.1:${entry.port}`;
}

export function LocalPortsPopover(props: LocalPortsPopoverProps) {
  const [internalOpen, setInternalOpen] = createSignal(false);
  const [entries, setEntries] = createSignal<readonly LocalPortEntry[]>([]);
  const [loadState, setLoadState] = createSignal<LoadState>('idle');
  const [error, setError] = createSignal<string>();
  const [killTarget, setKillTarget] = createSignal<LocalPortEntry>();
  const [killing, setKilling] = createSignal(false);

  const isOpen = () => props.open ?? internalOpen();
  const killHandler = () => props.onKill ?? props.source?.kill;

  const setOpen = (next: boolean) => {
    props.onOpenChange?.(next);
    if (props.open === undefined) setInternalOpen(next);
    if (next && props.source && loadState() === 'idle') {
      fireAndForget(refresh(), 'local-ports-list');
    }
  };

  const refresh = async () => {
    const source = props.source;
    if (!source) return;
    setLoadState('loading');
    setError(undefined);
    try {
      const result = await source.list();
      setEntries([...result].sort((a, b) => a.port - b.port));
      setLoadState('ready');
    } catch {
      setError(t('agentSession.portsReadFailed'));
      setLoadState('error');
    }
  };

  const copyUrl = async (entry: LocalPortEntry): Promise<boolean> => {
    const url = resolveLocalPortUrl(entry);
    if (!url) return false;
    try {
      if (props.onCopyUrl) {
        const result = await props.onCopyUrl(url, entry);
        return result !== false;
      }
      await navigator.clipboard.writeText(url);
      return true;
    } catch {
      setError(t('agentSession.portCopyFailed', { port: String(entry.port) }));
      return false;
    }
  };

  const openUrl = (entry: LocalPortEntry) => {
    const url = resolveLocalPortUrl(entry);
    if (!url) return;
    if (props.onOpenUrl) {
      props.onOpenUrl(url, entry);
      return;
    }
    window.open(url, '_blank', 'noopener,noreferrer');
  };

  const confirmKill = async () => {
    const target = killTarget();
    const handler = killHandler();
    if (!target || !handler) {
      setKillTarget(undefined);
      return;
    }
    setKilling(true);
    setError(undefined);
    try {
      await handler(target);
      setEntries((current) =>
        current.filter(
          (item) => !(item.port === target.port && item.pid === target.pid)
        )
      );
      setKillTarget(undefined);
    } catch {
      setError(t('agentSession.portStopFailed', { port: String(target.port) }));
      setKillTarget(undefined);
    } finally {
      setKilling(false);
    }
  };

  const viewState = () => {
    if (!props.source) return 'unavailable';
    if (loadState() === 'loading') return 'loading';
    if (loadState() === 'error') return 'error';
    if (entries().length === 0) return 'empty';
    return 'ready';
  };

  return (
    <>
      <Popover
        open={isOpen()}
        onOpenChange={setOpen}
        placement="bottom-end"
        gutter={6}
        fitViewport
        overflowPadding={8}
      >
        <Popover.Trigger
          as={Button}
          type="button"
          variant="ghost"
          size="sm"
          aria-label={t('agentSession.localPorts')}
          data-local-ports-trigger
        >
          <PlugsConnectedIcon class="size-3.5" />
          <span>{props.label ?? t('agentSession.ports')}</span>
          <Show when={entries().length > 0}>
            <Badge variant="secondary" size="xs">
              {entries().length}
            </Badge>
          </Show>
        </Popover.Trigger>
        <Popover.Portal>
          <MenuLayer>
            <Popover.Content
              class="menu-surface relative z-action-menu flex w-80 max-w-[calc(100vw-2rem)] flex-col gap-2 p-3 text-sm text-ink outline-none"
              data-local-ports-popover
              data-ports-state={viewState()}
            >
              <div class="flex items-center justify-between gap-2">
                <Popover.Title class="text-sm font-medium text-ink">
                  {t('agentSession.localDevPorts')}
                </Popover.Title>
                <div class="flex items-center gap-1">
                  <Show when={props.source}>
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon-xs"
                      aria-label={t('agentSession.refreshPorts')}
                      disabled={loadState() === 'loading'}
                      onClick={() =>
                        fireAndForget(refresh(), 'local-ports-refresh')
                      }
                    >
                      <ArrowsClockwiseIcon class="size-3.5" />
                    </Button>
                  </Show>
                  <Popover.CloseButton
                    as={Button}
                    type="button"
                    variant="ghost"
                    size="icon-xs"
                    aria-label={t('agentSession.closePorts')}
                  >
                    <XIcon class="size-3.5" />
                  </Popover.CloseButton>
                </div>
              </div>

              <Show when={error()}>
                <p role="alert" class="text-xs text-failure">
                  {error()}
                </p>
              </Show>

              <Switch>
                <Match when={!props.source}>
                  <p
                    role="status"
                    class="text-xs text-ink-muted"
                    data-local-ports-unavailable
                  >
                    {t('agentSession.portsUnavailable')}
                  </p>
                </Match>
                <Match when={loadState() === 'loading'}>
                  <p role="status" class="text-xs text-ink-muted">
                    {t('agentSession.checkingPorts')}
                  </p>
                </Match>
                <Match when={loadState() === 'ready' && entries().length === 0}>
                  <p
                    role="status"
                    class="text-xs text-ink-muted"
                    data-local-ports-empty
                  >
                    {t('agentSession.noPorts')}
                  </p>
                </Match>
                <Match when={entries().length > 0}>
                  <ul
                    class="flex max-h-64 flex-col gap-1 overflow-y-auto"
                    aria-label={t('agentSession.listeningPorts')}
                  >
                    <For each={entries()}>
                      {(entry) => {
                        const portUrl = () => resolveLocalPortUrl(entry);
                        return (
                          <li
                            class="flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 not-touch:hover:bg-hover"
                            data-local-port-row={entry.port}
                          >
                            <div class="flex min-w-0 flex-1 items-center gap-2">
                              <Badge variant="secondary" size="xs">
                                :{entry.port}
                              </Badge>
                              <div class="min-w-0">
                                <div class="truncate text-xs font-medium text-ink">
                                  {entry.process}
                                </div>
                                <Show when={entry.pid !== undefined}>
                                  <div class="text-xs text-ink-muted">
                                    PID {entry.pid}
                                  </div>
                                </Show>
                              </div>
                            </div>
                            <div class="flex shrink-0 items-center gap-1">
                              <CopyButton
                                type="button"
                                variant="ghost"
                                size="icon-xs"
                                aria-label={t('agentSession.portCopy', {
                                  port: String(entry.port),
                                })}
                                icon={<CopyIcon class="size-3.5" />}
                                disabled={!portUrl()}
                                onClick={() => copyUrl(entry)}
                              />
                              <Button
                                type="button"
                                variant="ghost"
                                size="icon-xs"
                                aria-label={t('agentSession.portOpen', {
                                  port: String(entry.port),
                                })}
                                disabled={!portUrl()}
                                onClick={() => openUrl(entry)}
                              >
                                <ArrowUpRightIcon class="size-3.5" />
                              </Button>
                              <Show when={killHandler()}>
                                <Button
                                  type="button"
                                  variant="danger-ghost"
                                  size="icon-xs"
                                  aria-label={t('agentSession.portStop', {
                                    port: String(entry.port),
                                  })}
                                  onClick={() => setKillTarget(entry)}
                                >
                                  <StopIcon class="size-3.5" />
                                </Button>
                              </Show>
                            </div>
                          </li>
                        );
                      }}
                    </For>
                  </ul>
                </Match>
              </Switch>
            </Popover.Content>
          </MenuLayer>
        </Popover.Portal>
      </Popover>

      <ConfirmDialog
        open={Boolean(killTarget())}
        onOpenChange={(open) => {
          if (!open && !killing()) setKillTarget(undefined);
        }}
        title={
          killTarget()
            ? t('agentSession.portStopQuestion', {
                port: String(killTarget()!.port),
              })
            : t('agentSession.stopProcessQuestion')
        }
        body={
          killTarget()
            ? t('agentSession.portStopBody', {
                process: `${killTarget()!.process}${killTarget()!.pid !== undefined ? ` (PID ${killTarget()!.pid})` : ''}`,
                port: String(killTarget()!.port),
              })
            : undefined
        }
        confirmLabel={t('agentSession.stopProcess')}
        cancelLabel={t('common.cancel')}
        tone="danger"
        pending={killing()}
        onConfirm={() => fireAndForget(confirmKill(), 'local-ports-kill')}
      />
    </>
  );
}
