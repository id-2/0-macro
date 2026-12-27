import { t } from '@app/lib/i18n';
import { ActionDialogShell, Button, Dialog } from '@ui';
import { For, type JSX, Match, Show, Switch } from 'solid-js';
import { match } from 'ts-pattern';
import type { PasskeyCeremony } from '../context/whatsapp-linked-context';
import type { PairingStep } from '../core/pairing';
import { ConnectionCode } from './connection-code';

const steps = () => [
  t('externalChat.stepOpen'),
  t('externalChat.stepSettings'),
  t('externalChat.stepLink'),
  t('externalChat.stepScan'),
];

/** A square the size of the QR, so the dialog keeps its layout between codes. */
function CodeBox(props: { children: JSX.Element; role?: 'status' }) {
  return (
    <div
      role={props.role}
      class="flex size-56 flex-col items-center justify-center gap-3 rounded-xl border border-edge-muted text-sm text-ink-muted"
    >
      {props.children}
    </div>
  );
}

function CodeSlot(props: {
  qr: string | undefined;
  refreshing: boolean;
  expired: boolean;
  onRetry: () => void;
}) {
  return (
    <div class="flex flex-col items-center">
      <Switch
        fallback={
          <CodeBox role="status">
            {props.refreshing
              ? t('externalChat.codeRefreshing')
              : t('externalChat.codePreparing')}
          </CodeBox>
        }
      >
        <Match when={props.qr}>
          {(qr) => (
            <ConnectionCode value={qr()} label={t('externalChat.codeLabel')} />
          )}
        </Match>
        <Match when={props.expired}>
          <CodeBox>
            <p role="status">{t('externalChat.codeExpired')}</p>
            <Button type="button" variant="primary" onClick={props.onRetry}>
              {t('externalChat.codeNew')}
            </Button>
          </CodeBox>
        </Match>
      </Switch>
    </div>
  );
}

function Steps() {
  return (
    <ol class="flex flex-col gap-2 text-sm text-ink-muted">
      <For each={steps()}>
        {(step, index) => (
          <li class="flex items-start gap-3">
            <span class="flex size-5 shrink-0 items-center justify-center rounded-full bg-hover text-xs font-medium text-ink">
              {index() + 1}
            </span>
            <span class="leading-5">{step}</span>
          </li>
        )}
      </For>
    </ol>
  );
}

/** How this device can answer WhatsApp's passkey challenge. */
export type PasskeyMode =
  | { kind: 'native' }
  | { kind: 'handoff'; desktopUrl: string }
  | { kind: 'unsupported' };

function PasskeyStep(props: {
  mode: PasskeyMode;
  challengeReady: boolean;
  ceremony: PasskeyCeremony;
  onConfirm: () => void;
  onHandOff: () => void;
}) {
  const running = () =>
    props.ceremony.kind === 'running' ? props.ceremony : undefined;
  const failure = () =>
    props.ceremony.kind === 'failed' ? props.ceremony.message : undefined;
  const fidoQr = () => {
    const event = running()?.event;
    return event?.type === 'qr' ? event.value : undefined;
  };
  const desktopUrl = () =>
    props.mode.kind === 'handoff' ? props.mode.desktopUrl : undefined;
  return (
    <div class="flex flex-col items-start gap-3" data-linked-passkey>
      <p class="text-sm font-medium text-ink">
        {t('externalChat.passkeyTitle')}
      </p>
      <Switch>
        <Match when={props.mode.kind === 'native'}>
          <p class="text-sm text-ink-muted">{t('externalChat.passkeyIntro')}</p>
          <Show when={fidoQr()}>
            {(value) => (
              <div class="flex w-full flex-col items-center gap-2">
                <ConnectionCode
                  value={value()}
                  label={t('externalChat.passkeyCodeLabel')}
                />
                <p class="text-xs text-ink-subtle">
                  {t('externalChat.passkeyCodeHint')}
                </p>
              </div>
            )}
          </Show>
          <Show when={running()?.event?.type === 'touch'}>
            <p role="status" class="text-sm text-ink">
              {t('externalChat.passkeyTouch')}
            </p>
          </Show>
          <Show when={running()?.event?.type === 'processing'}>
            <p role="status" class="text-sm text-ink-muted">
              {t('externalChat.passkeyChecking')}
            </p>
          </Show>
          <Show when={failure()}>
            {(message) => (
              <p role="alert" class="text-sm text-failure-ink">
                {message()}
              </p>
            )}
          </Show>
          <Button
            type="button"
            variant="primary"
            disabled={!props.challengeReady || !!running()}
            onClick={props.onConfirm}
          >
            {running()
              ? t('externalChat.passkeyWaiting')
              : failure()
                ? t('common.tryAgain')
                : t('externalChat.passkeyConfirm')}
          </Button>
        </Match>
        <Match when={desktopUrl()}>
          {(url) => (
            <>
              <p class="text-sm text-ink-muted">
                {t('externalChat.passkeyHandoff')}
              </p>
              <a
                href={url()}
                onClick={props.onHandOff}
                class="text-sm font-medium text-ink underline underline-offset-2"
              >
                {t('externalChat.passkeyContinue')}
              </a>
            </>
          )}
        </Match>
        <Match when={props.mode.kind === 'unsupported'}>
          <p role="alert" class="text-sm text-ink-muted">
            {t('externalChat.passkeyUnsupported')}
          </p>
        </Match>
      </Switch>
    </div>
  );
}

function description(step: PairingStep): string {
  return match(step)
    .with({ kind: 'preparing' }, { kind: 'scan' }, { kind: 'expired' }, () =>
      t('externalChat.pairScan')
    )
    .with({ kind: 'code' }, () => t('externalChat.pairType'))
    .with({ kind: 'passkey' }, () => t('externalChat.pairPasskey'))
    .with({ kind: 'connected' }, () => t('externalChat.pairConnected'))
    .with({ kind: 'failed' }, { kind: 'cancelled' }, () =>
      t('externalChat.pairAgain')
    )
    .exhaustive();
}

/**
 * Linking WhatsApp as a device. Pairing material stays inside this
 * `ph-no-capture` dialog, out of session replay.
 */
export function PairingDialog(props: {
  open: boolean;
  step: PairingStep;
  /** A code expired and its replacement is on its way. */
  refreshing: boolean;
  /** Asking for a new code failed; the last step stays up. */
  retryFailed: boolean;
  passkey: PasskeyMode;
  ceremony: PasskeyCeremony;
  onConfirmPasskey: () => void;
  /** The person continued in Macro desktop; closing must not cancel. */
  onHandOff: () => void;
  onRetry: () => void;
  onCancel: () => void;
}) {
  const qr = () => (props.step.kind === 'scan' ? props.step.qr : undefined);
  const code = () => (props.step.kind === 'code' ? props.step.code : undefined);
  return (
    <Dialog
      open={props.open}
      onOpenChange={(open) => {
        if (!open) props.onCancel();
      }}
      position="center"
      class="ph-no-capture w-110"
    >
      <ActionDialogShell>
        <ActionDialogShell.Body>
          <ActionDialogShell.Header>
            <ActionDialogShell.Title>
              {t('externalChat.pairTitle')}
            </ActionDialogShell.Title>
            <ActionDialogShell.Description>
              {description(props.step)}
            </ActionDialogShell.Description>
          </ActionDialogShell.Header>
          <Show when={props.retryFailed}>
            <p role="alert" class="text-sm text-failure-ink">
              {t('externalChat.codeNewFailed')}
            </p>
          </Show>
          <Switch>
            <Match
              when={
                props.step.kind === 'scan' ||
                props.step.kind === 'preparing' ||
                props.step.kind === 'expired'
              }
            >
              <CodeSlot
                qr={qr()}
                refreshing={props.refreshing}
                expired={props.step.kind === 'expired'}
                onRetry={props.onRetry}
              />
              <Steps />
            </Match>
            <Match when={code()}>
              {(code) => (
                <div class="flex flex-col items-center gap-4">
                  <p class="text-sm text-ink-muted">
                    {t('externalChat.codeType')}
                  </p>
                  <strong class="text-2xl tracking-widest text-ink">
                    {code()}
                  </strong>
                </div>
              )}
            </Match>
            <Match when={props.step.kind === 'passkey'}>
              <PasskeyStep
                mode={props.passkey}
                challengeReady={
                  props.step.kind === 'passkey' && !!props.step.challenge
                }
                ceremony={props.ceremony}
                onConfirm={props.onConfirmPasskey}
                onHandOff={props.onHandOff}
              />
            </Match>
            <Match when={props.step.kind === 'connected'}>
              <p role="status" class="text-sm text-ink-muted">
                {t('externalChat.pairLoading')}
              </p>
            </Match>
            <Match
              when={
                props.step.kind === 'failed' || props.step.kind === 'cancelled'
              }
            >
              <div class="flex flex-col items-start gap-3">
                <p role="alert" class="text-sm text-ink-muted">
                  {props.step.kind === 'cancelled'
                    ? t('externalChat.pairCancelled')
                    : t('externalChat.pairFailed')}
                </p>
                <Button type="button" variant="primary" onClick={props.onRetry}>
                  {t('externalChat.codeNew')}
                </Button>
              </div>
            </Match>
          </Switch>
        </ActionDialogShell.Body>
        <ActionDialogShell.Footer>
          <Button type="button" variant="ghost" onClick={props.onCancel}>
            {t('common.cancel')}
          </Button>
        </ActionDialogShell.Footer>
      </ActionDialogShell>
    </Dialog>
  );
}
