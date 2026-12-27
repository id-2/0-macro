import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { ActionDialogShell, Button, Checkbox, Dialog, Spinner } from '@ui';
import { createEffect, Match, Show, Switch } from 'solid-js';
import {
  confirmLabel,
  errorText,
  planTitle,
  resultLabel,
} from '../../components/labels';
import { PlanSummary } from '../../components/plan-summary';
import { pickText } from '../../core/localized';
import type { ApplyOutcome, Change, LocalizedText } from '../../core/types';
import {
  type ChangeFlow,
  type ChangePhase,
  canConfirm,
} from '../../primitives/change-flow';
import type { ChangeVersions } from '../../primitives/screen';

/** The phase when it is of kind `t`, else undefined; narrows for `Match`. */
function phaseOf<T extends ChangePhase['t']>(
  phase: ChangePhase,
  t: T
): Extract<ChangePhase, { t: T }> | undefined {
  return phase.t === t ? (phase as Extract<ChangePhase, { t: T }>) : undefined;
}

function outcomeText(
  outcome: ApplyOutcome,
  change: Change,
  name: string
): string {
  const version = outcome.activeVersion ?? '';
  if (outcome.application === 'applied')
    return resultLabel(change.kind, name, version);
  if (outcome.application === 'restart_pending')
    return t('extensions.resultRestartPending');
  if (outcome.application === 'cancelled')
    return t('extensions.resultCancelled');
  if (outcome.application === 'failed' && outcome.restored)
    return t('extensions.resultRestored', { version });
  if (outcome.application === 'refused')
    return t('extensions.resultRefused', { reason: errorText(outcome.code) });
  if (outcome.application === 'unknown') return t('extensions.resultUnknown');
  return t('extensions.resultFailed', { reason: errorText(outcome.code) });
}

function changesText(
  changes: LocalizedText | undefined,
  language: string
): string {
  return changes ? pickText(changes, language) : t('extensions.changesMissing');
}

/**
 * One dialog for install, enable, update, rollback, disable and remove. The
 * plan comes from the service. A widening plan needs the consent box ticked
 * before Confirm enables; Enter in the dialog never confirms by itself (F1).
 * Cancel is the first tab stop, so Kobalte's autofocus lands on it (FE-28).
 */
export function ChangeDialog(props: {
  flow: ChangeFlow;
  packageName: string;
  profileName: string;
  versions: ChangeVersions | undefined;
  language: string;
}) {
  const phase = () => props.flow.phase();
  const change = () => {
    const current = phase();
    return current.t === 'closed' ? undefined : current.change;
  };
  let cancelButton: HTMLButtonElement | undefined;
  createEffect(() => {
    if (phase().t !== 'review') return;
    queueMicrotask(() => cancelButton?.focus());
  });
  return (
    <Dialog
      open={phase().t !== 'closed'}
      onOpenChange={(open) => {
        if (!open && phase().t !== 'applying') props.flow.close();
      }}
      onOpenAutoFocus={(event) => {
        if (cancelButton) {
          event.preventDefault();
          cancelButton.focus();
        }
      }}
      position="center"
    >
      <ActionDialogShell>
        <ActionDialogShell.Body>
          <ActionDialogShell.Header>
            <ActionDialogShell.Title>
              <Show when={change()}>
                {(current) =>
                  planTitle(
                    current().kind,
                    props.packageName,
                    props.profileName
                  )
                }
              </Show>
            </ActionDialogShell.Title>
          </ActionDialogShell.Header>
          <div aria-live="polite" class="flex flex-col gap-3">
            <Switch>
              <Match when={phase().t === 'planning'}>
                <p class="flex items-center gap-2 text-sm text-ink-muted">
                  <Spinner size="sm" decorative />
                  {t('extensions.planLoading')}
                </p>
              </Match>
              <Match when={phaseOf(phase(), 'review')}>
                {(review) => (
                  <>
                    <Show when={props.versions}>
                      {(versions) => (
                        <section
                          class="rounded-xl bg-inset p-3 text-sm"
                          data-testid="change-versions"
                        >
                          <h3 class="font-medium text-ink tabular-nums">
                            {t('extensions.versionChange', {
                              from: versions().from,
                              to: versions().to,
                            })}
                          </h3>
                          <Show when={review().change.kind === 'update'}>
                            <p class="mt-1 text-ink-muted">
                              {changesText(versions().changes, props.language)}
                            </p>
                          </Show>
                        </section>
                      )}
                    </Show>
                    <PlanSummary
                      plan={review().plan}
                      language={props.language}
                    />
                    <Show when={review().plan.consent === 'required'}>
                      <Checkbox
                        checked={review().consentGiven}
                        onChange={(checked: boolean) =>
                          props.flow.setConsent(checked)
                        }
                      >
                        <Checkbox.Control class="border-ink-muted" />
                        <Checkbox.Label class="text-sm text-ink">
                          {t('extensions.planConsent', {
                            profile: props.profileName,
                          })}
                        </Checkbox.Label>
                      </Checkbox>
                    </Show>
                  </>
                )}
              </Match>
              <Match when={phase().t === 'applying'}>
                <p class="flex items-center gap-2 text-sm text-ink-muted">
                  <Spinner size="sm" decorative />
                  {t('extensions.progressApplying')}
                </p>
              </Match>
              <Match when={phaseOf(phase(), 'done')}>
                {(done) => (
                  <p class="text-sm text-ink" data-testid="change-result">
                    {outcomeText(
                      done().outcome,
                      done().change,
                      props.packageName
                    )}
                  </p>
                )}
              </Match>
              <Match when={phaseOf(phase(), 'failed')}>
                {(failed) => (
                  <p role="alert" class="text-sm text-failure">
                    {t('extensions.resultFailed', {
                      reason: errorText(failed().failure.code),
                    })}
                  </p>
                )}
              </Match>
              <Match when={phase().t === 'unknown'}>
                <p role="status" class="text-sm text-ink">
                  {t('extensions.resultUnknown')}
                </p>
              </Match>
            </Switch>
          </div>
        </ActionDialogShell.Body>
        <ActionDialogShell.Footer>
          <Switch>
            <Match when={phaseOf(phase(), 'review')}>
              {(review) => (
                <>
                  <Button
                    ref={cancelButton}
                    type="button"
                    variant="ghost"
                    onClick={() => props.flow.close()}
                  >
                    {t('extensions.cancel')}
                  </Button>
                  <Button
                    type="button"
                    variant={
                      review().change.kind === 'remove' ? 'danger' : 'primary'
                    }
                    disabled={!canConfirm(review())}
                    onClick={() =>
                      fireAndForget(props.flow.confirm(), 'extensions')
                    }
                  >
                    {confirmLabel(review().change.kind)}
                  </Button>
                </>
              )}
            </Match>
            <Match when={phase().t === 'unknown'}>
              <Button
                type="button"
                variant="ghost"
                onClick={() => props.flow.close()}
              >
                {t('extensions.close')}
              </Button>
              <Button
                type="button"
                variant="primary"
                onClick={() =>
                  fireAndForget(props.flow.checkStatus(), 'extensions')
                }
              >
                {t('extensions.checkStatus')}
              </Button>
            </Match>
            <Match when={phase().t !== 'applying'}>
              <Button
                type="button"
                variant="ghost"
                onClick={() => props.flow.close()}
              >
                {t('extensions.close')}
              </Button>
            </Match>
          </Switch>
        </ActionDialogShell.Footer>
      </ActionDialogShell>
    </Dialog>
  );
}
