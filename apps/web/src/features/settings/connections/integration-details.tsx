import { t } from '@app/lib/i18n';
import { ActionDialogShell, Button, Dialog } from '@ui';
import { For, type JSX, Show } from 'solid-js';
import { type ConnectionFact, connectionFactLabel } from './connection-facts';

/** The facts as a definition list: every line whole, never cut. */
export function ConnectionFactList(props: {
  facts: readonly ConnectionFact[];
  categories?: readonly string[];
}) {
  return (
    <dl class="flex flex-col gap-4 text-sm">
      <For each={props.facts}>
        {(fact) => (
          <div class="flex flex-col gap-1">
            <dt class="font-medium text-ink">{connectionFactLabel(fact.id)}</dt>
            <dd class="ph-no-capture break-words leading-5 text-ink-muted">
              {fact.text}
            </dd>
          </div>
        )}
      </For>
      <Show when={props.categories?.length}>
        <div class="flex flex-col gap-1">
          <dt class="font-medium text-ink">
            {t('settingsIntegrations.factCategories')}
          </dt>
          <dd class="leading-5 text-ink-muted">
            {props.categories?.join(', ')}
          </dd>
        </div>
      </Show>
    </dl>
  );
}

/**
 * What an integration does and what connecting it means, read before the
 * connection is made. With `onConnect`, it ends in the Connect button.
 */
export function IntegrationDetailsDialog(props: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Focus returns here on close. */
  opener?: HTMLElement;
  icon: JSX.Element;
  name: string;
  /** How it works and its status, under the name. */
  meta: JSX.Element;
  description: string;
  /** The app's own words about itself, when its catalog has them. */
  about?: string;
  /** Who handles the connection, when that is not Rox. */
  notice?: JSX.Element;
  facts: readonly ConnectionFact[];
  categories: readonly string[];
  /** Offered while the integration can be connected. */
  onConnect?: () => void;
}) {
  return (
    <Dialog
      open={props.open}
      onOpenChange={props.onOpenChange}
      position="center"
      visibleScrim
      class="w-130"
      onCloseAutoFocus={(event) => {
        event.preventDefault();
        props.opener?.focus();
      }}
    >
      <ActionDialogShell>
        <ActionDialogShell.Body>
          <ActionDialogShell.Header>
            <div class="flex items-center gap-3">
              <span
                aria-hidden="true"
                class="flex size-6 shrink-0 items-center justify-center [&_img]:size-6 [&_svg]:size-6"
              >
                {props.icon}
              </span>
              <ActionDialogShell.Title class="min-w-0 break-words">
                {props.name}
              </ActionDialogShell.Title>
            </div>
            <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-ink-muted">
              {props.meta}
            </div>
            <ActionDialogShell.Description class="ph-no-capture break-words">
              {props.description}
            </ActionDialogShell.Description>
            <Show when={props.about}>
              <p class="break-words text-sm leading-5 text-ink-muted">
                {props.about}
              </p>
            </Show>
          </ActionDialogShell.Header>
          {props.notice}
          <ConnectionFactList
            facts={props.facts}
            categories={props.categories}
          />
        </ActionDialogShell.Body>
        <ActionDialogShell.Footer>
          <Button
            variant="secondary"
            size="md"
            onClick={() => props.onOpenChange(false)}
          >
            {t('common.close')}
          </Button>
          <Show when={props.onConnect}>
            {(connect) => (
              <Button
                variant="primary"
                size="md"
                onClick={() => {
                  // Connect inside the click, or the browser blocks the
                  // provider's sign-in window.
                  const start = connect();
                  props.onOpenChange(false);
                  start();
                }}
              >
                {t('settingsIntegrations.connectNamed', { name: props.name })}
              </Button>
            )}
          </Show>
        </ActionDialogShell.Footer>
      </ActionDialogShell>
    </Dialog>
  );
}
