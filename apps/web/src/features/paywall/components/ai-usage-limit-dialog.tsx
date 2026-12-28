import { formatLocale, t } from '@app/lib/i18n';
import type { AiDenyCode } from '@service-auth/ai-billing-types';
import { Button, Dialog, InputGroup, Surface, Tabs, TextField } from '@ui';
import { type JSX, Match, Show, Switch } from 'solid-js';
import { match } from 'ts-pattern';
import { formatCreditBalance } from '../../usage/core/usage';

function title(code: AiDenyCode): string {
  return match(code)
    .with('ai_allowance_exhausted', () => t('settingsPaywall.exhausted'))
    .with('ai_free_allowance_exhausted', () =>
      t('settingsPaywall.freeExhausted')
    )
    .with('ai_overage_limit_reached', () => t('settingsPaywall.overage'))
    .with('ai_overage_payment_failed', () => t('settingsPaywall.paymentFailed'))
    .with('ai_agent_account_not_included', () =>
      t('settingsPaywall.agentNotIncluded')
    )
    .exhaustive();
}

export type PurchaseMode = 'credits' | 'auto-reload';

/**
 * Ways a paid user can keep going: buy credits once on the card on file (the
 * team's card for a member), or, for the payer, turn on Auto-Reload.
 */
export type PurchaseOffer = {
  mode: PurchaseMode;
  /** Credit packs in cents, and the one selected. */
  packsCents: number[];
  packCents: number;
  /** The purchase is charged to the team owner's card. */
  teamCard: boolean;
  /** The monthly credit limit, and what is left of it; absent with no limit. */
  limit?: { limitCents: number; remainingCents: number };
  /** The last one-time charge was declined. */
  creditsDeclined: boolean;
  /** Absent when Auto-Reload is already on. */
  autoReload?: {
    minimumBalanceCents: number;
    targetBalanceCents: number;
    /** Dollars, as typed; blank means no limit. */
    monthlyLimit: string;
    /** The card on file could not be charged; offer to add a payment method. */
    paymentFailed: boolean;
  };
  pending: boolean;
  error?: string;
};

export type AiUsageLimitDialogProps = {
  open: boolean;
  code?: AiDenyCode;
  freePlan: boolean;
  /** When the monthly allowance resets. */
  resetsAt?: string;
  offer?: PurchaseOffer;
  previewNotice?: string;
  onClose: () => void;
  onOpenSettings: () => void;
  onMode?: (mode: PurchaseMode) => void;
  onPack?: (cents: number) => void;
  onMonthlyLimit?: (value: string) => void;
  onBuyCredits?: () => void;
  onTurnOnAutoReload?: () => void;
  onAddPaymentMethod?: () => void;
};

function resetLabel(resetsAt: string | undefined) {
  const date = resetsAt ? new Date(resetsAt) : undefined;
  return date && !Number.isNaN(date.getTime())
    ? date.toLocaleDateString(formatLocale(), {
        month: 'short',
        day: 'numeric',
      })
    : undefined;
}

function DetailRow(props: { label: string; children: JSX.Element }) {
  return (
    <div class="flex min-h-12 items-center justify-between gap-4 px-4 py-2">
      <dt class="text-sm text-ink-muted">{props.label}</dt>
      <dd class="flex items-center text-right text-sm text-ink">
        {props.children}
      </dd>
    </div>
  );
}

export function AiUsageLimitDialogView(props: AiUsageLimitDialogProps) {
  // Nothing an agent account buys gives it Macro AI, so it gets no offers.
  const agentAccount = () => props.code === 'ai_agent_account_not_included';
  const shownOffer = () => (agentAccount() ? undefined : props.offer);
  const description = () => {
    if (agentAccount()) return t('settingsPaywall.agentNotIncludedHint');
    const reset = resetLabel(props.resetsAt);
    if (props.freePlan) return t('settingsPaywall.subscribe');
    const keepGoing = shownOffer()
      ? t('settingsPaywall.addToContinue')
      : t('settingsPaywall.checkOptions');
    return reset
      ? `${t('settingsPaywall.includedResets', { date: reset })} ${keepGoing}`
      : keepGoing;
  };
  const autoReloadMode = () =>
    shownOffer()?.mode === 'auto-reload' ? shownOffer()?.autoReload : undefined;
  const creditsMode = () =>
    shownOffer()?.mode === 'credits' ? shownOffer() : undefined;
  /** No pack fits in what is left of the monthly credit limit. */
  const limitReached = () => {
    const offer = creditsMode();
    return (
      !!offer?.limit &&
      offer.packsCents.every(
        (cents) => cents > (offer.limit?.remainingCents ?? 0)
      )
    );
  };
  /** A declined one-time charge the payer can fix with a new card. */
  const fixCard = () =>
    !!creditsMode()?.creditsDeclined && !shownOffer()?.teamCard;
  const error = () => {
    const offer = shownOffer();
    if (offer?.error) return offer.error;
    if (autoReloadMode()?.paymentFailed) return t('settingsPaywall.cantCharge');
    if (creditsMode()?.creditsDeclined)
      return offer?.teamCard
        ? t('settingsPaywall.teamDeclined')
        : t('settingsPaywall.declined');
    if (limitReached() && offer?.limit) {
      const limit = formatCreditBalance(offer.limit.limitCents);
      const reset = resetLabel(props.resetsAt);
      if (!offer.teamCard) return t('settingsPaywall.ownLimit', { limit });
      return reset
        ? t('settingsPaywall.teamLimitReset', { limit, date: reset })
        : t('settingsPaywall.teamLimit', { limit });
    }
  };
  const primaryLabel = () => {
    const offer = shownOffer();
    if (!offer)
      return props.freePlan
        ? t('settingsPaywall.viewPlans')
        : t('settingsPaywall.openUsage');
    if (offer.mode === 'credits') {
      if (fixCard())
        return offer.pending
          ? t('settingsPaywall.opening')
          : t('settingsPaywall.addPayment');
      return offer.pending
        ? t('settingsPaywall.charging')
        : t('settingsPaywall.buy', {
            amount: formatCreditBalance(offer.packCents),
          });
    }
    if (offer.autoReload?.paymentFailed)
      return offer.pending
        ? t('settingsPaywall.opening')
        : t('settingsPaywall.addPayment');
    return offer.pending
      ? t('settingsPaywall.turningOn')
      : t('settingsPaywall.turnOn');
  };
  const onPrimary = () => {
    const offer = shownOffer();
    if (!offer) return props.onOpenSettings();
    if (offer.mode === 'credits')
      return fixCard() ? props.onAddPaymentMethod?.() : props.onBuyCredits?.();
    if (offer.autoReload?.paymentFailed) return props.onAddPaymentMethod?.();
    props.onTurnOnAutoReload?.();
  };

  return (
    <Dialog
      open={props.open}
      onOpenChange={(open) => !open && props.onClose()}
      position="center"
      class="w-120"
    >
      <Surface depth={2} class="rounded-xl">
        <section class="flex flex-col font-sans">
          <header class="flex flex-col gap-1.5 p-6 pb-5">
            <Dialog.Title class="text-lg font-semibold text-ink">
              {title(props.code ?? 'ai_allowance_exhausted')}
            </Dialog.Title>
            <Dialog.Description class="text-sm text-ink-muted">
              {description()}
            </Dialog.Description>
            <Show when={props.previewNotice}>
              <p class="text-xs text-ink-extra-muted" role="status">
                {props.previewNotice}
              </p>
            </Show>
          </header>

          <Show when={shownOffer()}>
            {(offer) => (
              <div class="flex flex-col gap-3 px-6 pb-6">
                <Show when={offer().autoReload}>
                  <Tabs
                    aria-label={t('settingsPaywall.howToAdd')}
                    size="sm"
                    fullWidth
                    options={[
                      { value: 'credits', label: t('settingsPaywall.oneTime') },
                      {
                        value: 'auto-reload',
                        label: t('settingsPaywall.auto'),
                      },
                    ]}
                    value={offer().mode}
                    onChange={(mode) => props.onMode?.(mode)}
                  />
                </Show>
                <dl class="divide-y divide-edge-muted rounded-lg border border-edge-muted">
                  <Switch>
                    <Match when={autoReloadMode()}>
                      {(reload) => (
                        <>
                          <DetailRow label={t('settingsPaywall.reload')}>
                            {t('settingsPaywall.reloadRule', {
                              target: formatCreditBalance(
                                reload().targetBalanceCents
                              ),
                              minimum: formatCreditBalance(
                                reload().minimumBalanceCents
                              ),
                            })}
                          </DetailRow>
                          <DetailRow label={t('settingsPaywall.monthlyLimit')}>
                            <TextField
                              value={reload().monthlyLimit}
                              onChange={(value) =>
                                props.onMonthlyLimit?.(value)
                              }
                            >
                              <TextField.Label class="sr-only">
                                {t('settingsPaywall.monthlySpendLimit')}
                              </TextField.Label>
                              <InputGroup size="md" class="w-28">
                                <TextField.Input
                                  as={InputGroup.Input}
                                  inputMode="decimal"
                                  class="text-right text-sm"
                                  placeholder={t('settingsPaywall.none')}
                                />
                                <InputGroup.Addon aria-hidden="true">
                                  $
                                </InputGroup.Addon>
                              </InputGroup>
                            </TextField>
                          </DetailRow>
                          <DetailRow label={t('settingsPaywall.payment')}>
                            {t('settingsPaywall.cardOnFile')}
                          </DetailRow>
                        </>
                      )}
                    </Match>
                    <Match when={offer().mode === 'credits'}>
                      <DetailRow label={t('settingsPaywall.amount')}>
                        <Tabs
                          aria-label={t('settingsPaywall.creditAmount')}
                          size="sm"
                          options={offer().packsCents.map((cents) => ({
                            value: String(cents),
                            label: formatCreditBalance(cents),
                            disabled:
                              offer().limit !== undefined &&
                              cents > (offer().limit?.remainingCents ?? 0),
                          }))}
                          value={String(offer().packCents)}
                          onChange={(cents) => props.onPack?.(Number(cents))}
                        />
                      </DetailRow>
                      <Show when={offer().limit}>
                        {(limit) => (
                          <DetailRow
                            label={
                              offer().teamCard
                                ? t('settingsPaywall.teamMonthlyLimit')
                                : t('settingsPaywall.monthlyLimit')
                            }
                          >
                            {t('settingsPaywall.left', {
                              left: formatCreditBalance(limit().remainingCents),
                              limit: formatCreditBalance(limit().limitCents),
                            })}
                          </DetailRow>
                        )}
                      </Show>
                      <DetailRow label={t('settingsPaywall.payment')}>
                        {offer().teamCard
                          ? t('settingsPaywall.ownerCard')
                          : t('settingsPaywall.cardOnFile')}
                      </DetailRow>
                    </Match>
                  </Switch>
                </dl>
                <p class="text-xs text-ink-extra-muted">
                  {autoReloadMode()
                    ? t('settingsPaywall.autoHint')
                    : offer().teamCard
                      ? t('settingsPaywall.teamHint')
                      : t('settingsPaywall.ownHint')}
                </p>
                <Show when={error()}>
                  {(message) => (
                    <p class="text-sm text-failure-ink" role="alert">
                      {message()}
                    </p>
                  )}
                </Show>
              </div>
            )}
          </Show>

          <footer class="flex flex-col-reverse gap-2 border-t border-edge-muted px-6 py-4 sm:flex-row sm:items-center sm:justify-between">
            <Show
              when={shownOffer()}
              fallback={<span class="hidden sm:block" />}
            >
              <Button
                variant="ghost"
                class="sm:-ml-3"
                onClick={props.onOpenSettings}
              >
                {t('settingsPaywall.usageSettings')}
              </Button>
            </Show>
            <Show
              when={!agentAccount()}
              fallback={
                <Button variant="primary" onClick={props.onClose}>
                  {t('settingsPaywall.gotIt')}
                </Button>
              }
            >
              <div class="flex flex-col-reverse gap-2 sm:flex-row">
                <Button variant="ghost" onClick={props.onClose}>
                  {t('settingsPaywall.dismiss')}
                </Button>
                <Button
                  variant="primary"
                  disabled={
                    shownOffer()?.pending || (limitReached() && !fixCard())
                  }
                  onClick={onPrimary}
                >
                  {primaryLabel()}
                </Button>
              </div>
            </Show>
          </footer>
        </section>
      </Surface>
    </Dialog>
  );
}
