import { formatLocale, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { throwOnErr } from '@core/util/result';
import { teamAgentKeys } from '@queries/team-agents/keys';
import { teamAgentsClient } from '@service-auth/team-agents';
import { useQuery } from '@tanstack/solid-query';
import { ActionDialogShell, Button, Dialog } from '@ui';
import {
  createSignal,
  For,
  Match,
  onCleanup,
  onMount,
  Show,
  Switch,
} from 'solid-js';

function formatWhen(value: string | null | undefined): string {
  if (!value) return '';
  return new Intl.DateTimeFormat(formatLocale(), {
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  }).format(new Date(value));
}

/**
 * Where a revoked address stands, under the address. Right after a revoke it
 * takes the focus, since the revoke button and its dialog are gone.
 */
export function RevokedNotice(props: {
  revokedAt: string;
  focusOnMount?: boolean;
}) {
  let notice: HTMLParagraphElement | undefined;
  onMount(() => {
    if (props.focusOnMount) notice?.focus();
  });
  return (
    <p
      ref={notice}
      tabIndex={-1}
      data-teammate-mail-revoked
      class="px-4 pb-3 text-xs text-ink-muted outline-none"
    >
      {t('teammateSidebar.mailRevoked', { date: formatWhen(props.revokedAt) })}
    </p>
  );
}

/**
 * Revokes the agent's address after showing what depends on it: its unsent
 * sends fail, its mail expectations stop, and its routines can no longer
 * send from it. The mail stays readable. There is no undo.
 */
export function RevokeAddressButton(props: {
  agentUserId: string;
  name: string;
  onRevoked: () => void;
}) {
  const [open, setOpen] = createSignal(false);
  let trigger: HTMLButtonElement | undefined;
  return (
    <>
      <Button
        ref={trigger}
        data-teammate-mail-revoke
        size="sm"
        variant="ghost"
        class="mx-4 mb-3 self-start text-failure"
        onClick={() => setOpen(true)}
      >
        {t('teammateSidebar.mailRevoke')}
      </Button>
      <Show when={open()}>
        <RevokeDialog
          agentUserId={props.agentUserId}
          name={props.name}
          onClose={() => setOpen(false)}
          onRevoked={props.onRevoked}
          onCloseAutoFocus={(event) => {
            // The trigger is gone once the address is revoked.
            if (trigger?.isConnected) {
              event.preventDefault();
              trigger.focus();
            }
          }}
        />
      </Show>
    </>
  );
}

// Revokes made in this session, by agent. A revoke can't be undone, so this
// holds even when the mailbox reread after it fails or comes from a cache.
const [revokedHere, setRevokedHere] = createSignal<ReadonlyMap<string, string>>(
  new Map()
);

/** When this session revoked the agent's address, if it did. */
export function revokedInSession(agentUserId: string): string | undefined {
  return revokedHere().get(agentUserId);
}

let dialogsOpened = 0;

function RevokeDialog(props: {
  agentUserId: string;
  name: string;
  onClose: () => void;
  onRevoked: () => void;
  onCloseAutoFocus: (event: Event) => void;
}) {
  // Never from a cache or an earlier opening: the revoke is confirmed against
  // what depends on the address now.
  const opening = ++dialogsOpened;
  const dependents = useQuery(() => ({
    queryKey: [
      ...teamAgentKeys.mailboxDependents(props.agentUserId).queryKey,
      opening,
    ],
    queryFn: () =>
      throwOnErr(() => teamAgentsClient.mailboxDependents(props.agentUserId)),
    staleTime: 0,
    gcTime: 0,
  }));
  const fresh = () => dependents.isSuccess && !dependents.isFetching;
  const [pending, setPending] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  let disposed = false;
  onCleanup(() => {
    disposed = true;
  });

  const nothing = () => {
    const found = dependents.data;
    return (
      !!found &&
      found.queuedSends.length === 0 &&
      found.expectations.length === 0 &&
      found.routines.length === 0
    );
  };

  const revoke = async () => {
    setPending(true);
    setFailed(false);
    try {
      const revoked = await throwOnErr(() =>
        teamAgentsClient.revokeMailbox(props.agentUserId)
      );
      if (!disposed) props.onRevoked();
      // Swaps the pane to the revoked notice; this dialog goes with the button.
      setRevokedHere((current) =>
        new Map(current).set(props.agentUserId, revoked.revokedAt)
      );
      if (!disposed) props.onClose();
    } catch {
      if (!disposed) setFailed(true);
    } finally {
      if (!disposed) setPending(false);
    }
  };

  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next && !pending()) props.onClose();
      }}
      onCloseAutoFocus={props.onCloseAutoFocus}
      position="center"
      class="w-110"
      visibleScrim
    >
      <ActionDialogShell>
        <ActionDialogShell.Body>
          <ActionDialogShell.Header>
            <ActionDialogShell.Title>
              {t('teammateSidebar.mailRevokeTitle', { name: props.name })}
            </ActionDialogShell.Title>
          </ActionDialogShell.Header>
          <p class="text-sm">{t('teammateSidebar.mailRevokeBody')}</p>
          <Switch>
            <Match when={!fresh() && !dependents.isError}>
              <p class="text-sm text-ink-muted">
                {t('teammateSidebar.mailRevokeChecking')}
              </p>
            </Match>
            <Match when={dependents.isError}>
              <p role="alert" class="text-sm text-failure">
                {t('teammateSidebar.mailRevokeCheckFailed')}
              </p>
            </Match>
            <Match when={nothing()}>
              <p class="text-sm text-ink-muted">
                {t('teammateSidebar.mailRevokeNothing')}
              </p>
            </Match>
            <Match when={dependents.data}>
              {(found) => (
                <div data-teammate-mail-dependents class="flex flex-col gap-3">
                  <DependentList
                    title={t('teammateSidebar.mailRevokeQueued')}
                    items={found()
                      .queuedSends.filter((send) => send.sendState === 'queued')
                      .map((send) =>
                        t('teammateSidebar.mailRevokeSend', {
                          subject: send.subject,
                          recipients: send.recipients.join(', '),
                        })
                      )}
                  />
                  <DependentList
                    title={t('teammateSidebar.mailRevokeSending')}
                    items={found()
                      .queuedSends.filter((send) => send.sendState !== 'queued')
                      .map((send) =>
                        t('teammateSidebar.mailRevokeSend', {
                          subject: send.subject,
                          recipients: send.recipients.join(', '),
                        })
                      )}
                  />
                  <DependentList
                    title={t('teammateSidebar.mailRevokeExpected')}
                    items={found().expectations.map((expectation) =>
                      t('teammateSidebar.mailRevokeExpectation', {
                        domain: expectation.fromDomain,
                        time: formatWhen(expectation.until),
                      })
                    )}
                  />
                  <DependentList
                    title={t('teammateSidebar.mailRevokeRoutines')}
                    items={found().routines.map((routine) =>
                      routine.enabled
                        ? routine.name
                        : t('teammateSidebar.mailRevokeRoutineOff', {
                            name: routine.name,
                          })
                    )}
                  />
                </div>
              )}
            </Match>
          </Switch>
          <Show when={failed()}>
            <p role="alert" class="text-sm text-failure">
              {t('teammateSidebar.mailRevokeFailed')}
            </p>
          </Show>
        </ActionDialogShell.Body>
        <ActionDialogShell.Footer>
          <Button
            type="button"
            variant="ghost"
            disabled={pending()}
            onClick={props.onClose}
          >
            {t('common.cancel')}
          </Button>
          <Button
            type="button"
            variant="danger"
            disabled={pending() || !fresh()}
            onClick={() =>
              fireAndForget(revoke(), 'teammate-sidebar.revoke-mail-address')
            }
          >
            {pending()
              ? t('teammateSidebar.mailRevoking')
              : t('teammateSidebar.mailRevoke')}
          </Button>
        </ActionDialogShell.Footer>
      </ActionDialogShell>
    </Dialog>
  );
}

function DependentList(props: { title: string; items: string[] }) {
  return (
    <Show when={props.items.length > 0}>
      <section class="flex flex-col gap-1">
        <h3 class="text-xs font-medium text-ink-muted">{props.title}</h3>
        <ul class="flex flex-col gap-0.5 text-sm">
          <For each={props.items}>
            {(item) => <li class="break-words">{item}</li>}
          </For>
        </ul>
      </section>
    </Show>
  );
}
