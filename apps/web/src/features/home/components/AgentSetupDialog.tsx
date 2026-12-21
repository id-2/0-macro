import { ROUTER_BASE_CONCAT } from '@app/constants/routerBase';
import { t } from '@app/lib/i18n';
import { useSettingsState } from '@core/constant/SettingsState';
import XIcon from '@icon/system/regular/x.svg';
import { Button, ConfirmDialog, Dialog, Panel } from '@ui';
import {
  createEffect,
  createSignal,
  createUniqueId,
  For,
  Match,
  on,
  Show,
  Switch,
  type JSX,
} from 'solid-js';
import {
  type SetupCapability,
  type SetupClient,
  type SetupRun,
  setupScreen,
} from '../agent-setup';
import {
  setupClients,
  setupCopy,
  setupInstructions,
  setupItemLabel,
} from '../agent-setup-copy';
import type { AgentSetup } from '../create-agent-setup';
import { AgentSetupArchive } from './AgentSetupArchive';
import { AgentSetupConnections } from './AgentSetupConnections';

const workSteps = ['memory', 'history', 'connections', 'workspace'] as const;

function CopyText(props: { label: string; text: string }) {
  const [result, setResult] = createSignal<'copied' | 'failed'>();
  createEffect(
    on(
      () => props.text,
      () => setResult(undefined)
    )
  );
  return (
    <div class="grid gap-1.5">
      <pre class="select-text whitespace-pre-wrap wrap-anywhere rounded-md border border-edge-muted bg-surface-subtle p-2 text-xs text-ink">
        {props.text}
      </pre>
      <div class="flex flex-wrap items-center gap-2">
        <Button
          type="button"
          variant="secondary"
          size="sm"
          onClick={async () => {
            try {
              await navigator.clipboard.writeText(props.text);
              setResult('copied');
            } catch {
              setResult('failed');
            }
          }}
        >
          {props.label}
        </Button>
        <Show when={result()}>
          <span role="status" class="text-ink-muted">
            {result() === 'copied'
              ? setupCopy().copied
              : setupCopy().copyFailed}
          </span>
        </Show>
      </div>
    </div>
  );
}

function ConnectStep(props: { setup: AgentSetup; url: string }) {
  const fallbackClient = () =>
    setupClients.find(({ id }) => id === props.setup.status()?.run?.client)?.id;
  const [chosen, setChosen] = createSignal<SetupClient>();
  const client = () => chosen() ?? fallbackClient();
  const [otherCapability, setOtherCapability] = createSignal<SetupCapability>(
    props.setup.status()?.run?.capability ?? 'cloud'
  );
  const clientField = createUniqueId();
  const capabilityField = createUniqueId();
  const choose = (id: SetupClient, capability: SetupCapability) => {
    setChosen(id);
    void props.setup.start({ client: id, capability });
  };

  return (
    <>
      <fieldset class="grid gap-2" disabled={props.setup.busy()}>
        <legend class="mb-2 font-medium">{setupCopy().choose}</legend>
        <div class="flex flex-wrap gap-2">
          <For each={setupClients}>
            {(option) => (
              <label class="flex cursor-pointer items-center gap-1.5 rounded-md border border-edge-muted px-2 py-1.5 has-checked:bg-surface-subtle">
                <input
                  type="radio"
                  name={clientField}
                  checked={client() === option.id}
                  onChange={() =>
                    choose(
                      option.id,
                      option.id === 'other'
                        ? otherCapability()
                        : option.capability
                    )
                  }
                />
                {'label' in option ? option.label : setupCopy().other}
              </label>
            )}
          </For>
        </div>
      </fieldset>
      <Show when={client() === 'other'}>
        <fieldset class="flex flex-wrap gap-3" disabled={props.setup.busy()}>
          <legend class="mb-2 text-ink-muted">{setupCopy().files}</legend>
          <For each={['local', 'cloud'] as const}>
            {(value) => (
              <label class="flex items-center gap-1.5">
                <input
                  type="radio"
                  name={capabilityField}
                  checked={otherCapability() === value}
                  onChange={() => {
                    setOtherCapability(value);
                    choose('other', value);
                  }}
                />
                {setupCopy()[value]}
              </label>
            )}
          </For>
        </fieldset>
      </Show>
      <Show when={client()}>
        {(selected) => (
          <>
            <p class="text-ink-muted">{setupInstructions(selected())}</p>
            <Show when={selected() === 'cursor'}>
              <pre class="select-text whitespace-pre-wrap wrap-anywhere rounded-md border border-edge-muted bg-surface-subtle p-2 text-xs">
                {JSON.stringify(
                  { mcpServers: { rox: { url: props.url } } },
                  null,
                  2
                )}
              </pre>
            </Show>
            <Show when={selected() === 'cli'}>
              <pre class="select-text whitespace-pre-wrap wrap-anywhere rounded-md border border-edge-muted bg-surface-subtle p-2 text-xs">
                {(() => {
                  const address = `'${props.url.replaceAll("'", "'\"'\"'")}'`;
                  return `Claude Code\nclaude mcp add --transport http rox ${address}\n\nCodex CLI\ncodex mcp add rox --url ${address}`;
                })()}
              </pre>
            </Show>
          </>
        )}
      </Show>
      <div class="grid gap-1">
        <h3 class="font-medium">{setupCopy().address}</h3>
        <CopyText label={setupCopy().copyAddress} text={props.url} />
      </div>
      <Show when={!props.setup.status()?.connection}>
        <p role="status" class="text-ink-muted">
          {setupCopy().waiting}
        </p>
      </Show>
      <Show when={client() && props.setup.actionError()}>
        <Button
          variant="secondary"
          size="sm"
          type="button"
          class="justify-self-start"
          onClick={() => {
            const choice = setupClients.find(({ id }) => id === client());
            if (choice)
              choose(
                choice.id,
                choice.id === 'other' ? otherCapability() : choice.capability
              );
          }}
        >
          {setupCopy().retry}
        </Button>
      </Show>
    </>
  );
}

function RunDetails(props: { run: SetupRun }) {
  const entries = () => Object.entries(props.run.itemCounts);
  return (
    <>
      <ul class="grid gap-1" aria-label={setupCopy().progress}>
        <For each={workSteps}>
          {(step) => (
            <li class="flex items-baseline justify-between gap-2 border-b border-edge-muted py-1">
              <span>{setupCopy()[step]}</span>
              <Show
                when={props.run.completedSteps.includes(step)}
                fallback={
                  <span class="text-ink-muted">
                    {props.run.nextStep === step
                      ? setupCopy().inProgress
                      : setupCopy().pending}
                  </span>
                }
              >
                <span class="text-success">{setupCopy().done}</span>
              </Show>
            </li>
          )}
        </For>
      </ul>
      <section class="grid gap-1.5">
        <h3 class="font-medium">{setupCopy().items}</h3>
        <Show
          when={entries().length > 0}
          fallback={<p class="text-ink-muted">{setupCopy().emptyItems}</p>}
        >
          <dl class="grid grid-cols-[1fr_auto] gap-x-2 gap-y-1">
            <For each={entries()}>
              {([kind, count]) => (
                <>
                  <dt>{setupItemLabel(kind)}</dt>
                  <dd class="tabular-nums">{count}</dd>
                </>
              )}
            </For>
          </dl>
        </Show>
      </section>
    </>
  );
}

function RunPanel(props: {
  setup: AgentSetup;
  host: () => HTMLElement | undefined;
  run: SetupRun;
  screen: 'progress' | 'expired' | 'complete';
}) {
  const [confirm, setConfirm] = createSignal(false);
  return (
    <>
      <Show when={props.screen === 'expired'}>
        <p role="status" class="text-ink-muted">
          {setupCopy().expired}
        </p>
        <Button
          type="button"
          size="sm"
          variant="secondary"
          class="justify-self-start"
          disabled={props.setup.busy()}
          onClick={() => void props.setup.start({})}
        >
          {setupCopy().renew}
        </Button>
      </Show>
      <Show when={props.screen === 'complete'}>
        <p role="status" class="font-medium text-success">
          {setupCopy().complete}
        </p>
      </Show>
      <Show when={props.run.state !== 'waiting'}>
        <RunDetails run={props.run} />
        <AgentSetupConnections
          live={props.screen === 'progress'}
          container={props.host}
        />
        <Show when={props.run.capability === 'cloud'}>
          <AgentSetupArchive
            runId={props.run.id}
            writable={props.screen === 'progress'}
          />
        </Show>
        <Button
          type="button"
          size="sm"
          variant="secondary"
          class="justify-self-start"
          disabled={props.setup.busy()}
          onClick={() => setConfirm(true)}
        >
          {setupCopy().undo}
        </Button>
      </Show>
      <ConfirmDialog
        open={confirm()}
        onOpenChange={setConfirm}
        tone="danger"
        class="motion-reduce:animate-none"
        title={setupCopy().undoTitle}
        body={setupCopy().undoBody}
        cancelLabel={t('common.cancel')}
        confirmLabel={setupCopy().undo}
        onConfirm={() => {
          setConfirm(false);
          void props.setup.rollback(props.run.id);
        }}
      />
    </>
  );
}

export function AgentSetupDialog(props: { setup: AgentSetup }) {
  const { openSettings } = useSettingsState();
  const [host, setHost] = createSignal<HTMLElement>();
  const run = () => props.setup.status()?.run;
  const screen = () => setupScreen(run());
  const liveStep = () =>
    screen() === 'connect'
      ? 'connect'
      : screen() === 'prompt'
        ? 'prompt'
        : 'progress';
  let title!: HTMLElement;
  createEffect(
    on(
      screen,
      () => {
        // A remotely completed step can remove the current button. Return focus to
        // the dialogue heading in that case, not away from a still-focused control.
        queueMicrotask(() => {
          if (document.activeElement === document.body && title?.isConnected)
            title.focus();
        });
      },
      { defer: true }
    )
  );
  const manual: JSX.EventHandler<HTMLAnchorElement, MouseEvent> = (event) => {
    if (
      event.button !== 0 ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey
    )
      return;
    event.preventDefault();
    props.setup.show(false);
    openSettings('Connected');
  };
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && props.setup.show(false)}
      contentRef={setHost}
      class="w-144 max-w-[calc(100vw-16px)] motion-reduce:animate-none"
      aria-label={setupCopy().title}
      visibleScrim
    >
      <Panel depth={2} class="max-h-[78dvh] rounded-xl text-ink">
        <Panel.Header class="gap-2 px-3">
          <Dialog.CloseButton
            as={Button}
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label={t('common.close')}
          >
            <XIcon class="size-4" aria-hidden="true" />
          </Dialog.CloseButton>
          <Dialog.Title as="h2" class="m-0 text-base font-medium">
            <span ref={title} tabIndex={-1}>
              {setupCopy().title}
            </span>
          </Dialog.Title>
        </Panel.Header>
        <Panel.Body scroll>
          <div class="grid gap-3 px-4 py-3 text-sm">
            <ol
              class="grid grid-cols-3 gap-2 border-b border-edge-muted pb-2 text-xs"
              aria-label={setupCopy().title}
            >
              <For each={['connect', 'prompt', 'progress'] as const}>
                {(step, index) => (
                  <li
                    aria-current={liveStep() === step ? 'step' : undefined}
                    classList={{
                      'font-medium text-ink': liveStep() === step,
                      'text-ink-muted': liveStep() !== step,
                    }}
                  >
                    {index() + 1}. {setupCopy()[step]}
                  </li>
                )}
              </For>
            </ol>
            <Show when={props.setup.readError()}>
              <div class="flex flex-wrap items-center gap-2" role="status">
                <span>{setupCopy().readFailed}</span>
                <Button
                  type="button"
                  size="sm"
                  variant="secondary"
                  onClick={props.setup.retry}
                >
                  {setupCopy().retry}
                </Button>
              </div>
            </Show>
            <Show when={props.setup.actionError()}>
              <p role="alert">{props.setup.actionError()}</p>
            </Show>
            <Show when={props.setup.status()?.connection}>
              {(connection) => (
                <p role="status" class="text-success">
                  {setupCopy().connected}: {connection().clientName}
                </p>
              )}
            </Show>
            <Show
              when={props.setup.status()}
              fallback={
                <Show when={!props.setup.readError()}>
                  <p role="status">{setupCopy().loading}</p>
                </Show>
              }
            >
              <Switch>
                <Match when={screen() === 'connect'}>
                  <Show
                    when={props.setup.status()?.mcpUrl}
                    fallback={<p>{setupCopy().noUrl}</p>}
                  >
                    {(url) => <ConnectStep setup={props.setup} url={url()} />}
                  </Show>
                </Match>
                <Match when={screen() === 'prompt'}>
                  <p>{setupCopy().promptHelp}</p>
                  <CopyText
                    label={setupCopy().copyPrompt}
                    text={setupCopy().promptText}
                  />
                  <p role="status" class="text-ink-muted">
                    {setupCopy().waitingAgent}
                  </p>
                </Match>
                <Match when={screen() === 'rolled_back'}>
                  <p role="status" class="font-medium">
                    {setupCopy().rolledBack}
                  </p>
                  <p>
                    {setupCopy().preserved}: {run()?.preservedCount ?? 0}
                  </p>
                </Match>
                <Match when={run()?.id} keyed>
                  <RunPanel
                    setup={props.setup}
                    host={host}
                    run={run()!}
                    screen={screen() as 'progress' | 'expired' | 'complete'}
                  />
                </Match>
              </Switch>
            </Show>
            <a
              href={`${ROUTER_BASE_CONCAT}settings/connections`}
              class="justify-self-start text-ink-muted underline hover:text-ink"
              onClick={manual}
            >
              {setupCopy().manual}
            </a>
          </div>
        </Panel.Body>
      </Panel>
    </Dialog>
  );
}
