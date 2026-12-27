import { For, Show } from 'solid-js';
import {
  canPurchase,
  catalogPlan,
  catalogRow,
  PLAN_CATALOG,
  type PlanCatalog,
  type PlanId,
  planValueLabel,
} from '../../marketing/core/plan-catalog';
import { signupComparison, signupTerms } from '../core/planComparison';

export function PlanComparison(props: {
  onContinueGuest: () => void;
  onBackToPro: () => void;
  catalog?: PlanCatalog<PlanId>;
}) {
  const catalog = () => props.catalog ?? PLAN_CATALOG;
  const free = () => catalogPlan(catalog(), 'free');
  const pro = () => catalogPlan(catalog(), 'pro');
  const freeValue = (row: string) =>
    planValueLabel(catalogRow(catalog(), row).values.free);
  return (
    <section class="mx-auto w-full max-w-[608px] px-6 pb-20 pt-20 font-[Inter_Variable] text-sm leading-7 text-ink-muted sm:pb-28 sm:pt-24 sm:text-[15px]">
      <div class="mb-10 h-px w-12 bg-edge" aria-hidden="true" />
      <p class="mb-4 text-xs text-ink-extra-muted">Guest & Pro</p>
      <h2
        tabindex="-1"
        class="mb-7 text-2xl font-medium leading-8 tracking-tight text-ink outline-none sm:text-[28px] sm:leading-9"
      >
        Choose what works for you.
      </h2>
      <p>
        Join your workspace as a Guest for free, with no credit card needed.
<<<<<<< HEAD
        Connect {freeValue('emailAccounts').toLowerCase()} email accounts, use{' '}
        {freeValue('models')}, and keep up to {freeValue('storage')} of files.
        Emails you send include a “Sent with Rox” footer.
||||||| 969dd62ca1
        Connect up to two email accounts, use Gemini 4 Hydrogen, and keep up to
        5 GB of files. Emails you send include a “Sent with Macro” footer.
=======
        Connect up to two email accounts, use Gemini 4 Hydrogen, and keep up to
        5 GB of files.
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
      </p>
      <p class="mt-5">
        Pro removes the account limit, unlocks every AI model, and gives you
        more storage and team features.
      </p>

      <div class="mt-10">
        <table class="w-full table-fixed border-collapse text-left text-xs leading-5 sm:text-sm sm:leading-6">
          <caption class="sr-only">
            Compare Guest access and Pro features
          </caption>
          <thead>
            <tr class="border-b border-edge">
              <th
                scope="col"
                class="w-[38%] pb-5 pr-3 align-top font-medium text-ink sm:pr-6"
              >
                What’s included
              </th>
              <th
                scope="col"
                class="w-[31%] pb-5 pr-3 align-top font-medium text-ink sm:pr-6"
              >
                Guest
                <span class="mt-1.5 block text-xs font-normal leading-5 text-ink-muted">
                  {signupTerms(free())}
                </span>
              </th>
              <th
                scope="col"
                class="w-[31%] pb-5 align-top font-medium text-ink"
              >
                Pro
                <span class="mt-1.5 block text-xs font-normal leading-5 text-ink-muted [overflow-wrap:anywhere]">
                  {signupTerms(pro())}
                </span>
              </th>
            </tr>
          </thead>
          <tbody>
            <For each={signupComparison(catalog())}>
              {(row) => (
                <tr class="border-b border-edge-muted last:border-b-0">
                  <th
                    scope="row"
                    class="py-4 pr-3 align-top font-normal text-ink-muted sm:py-5 sm:pr-6"
                  >
                    {row.feature}
                  </th>
                  <td class="py-4 pr-3 align-top text-ink-muted sm:py-5 sm:pr-6">
                    {row.free}
                  </td>
                  <td class="py-4 align-top text-ink-muted sm:py-5">
                    {row.pro}
                  </td>
                </tr>
              )}
            </For>
          </tbody>
          <tfoot>
            <tr>
              <td />
              <td class="pt-6 pr-3 align-top sm:pr-6">
                <Show when={canPurchase(free())}>
                  <button
                    type="button"
                    onClick={props.onContinueGuest}
                    class="flex min-h-10 w-full max-w-40 items-center justify-center gap-2 rounded-full border border-edge px-2 py-2 text-center text-[11px] font-medium leading-4 text-ink-muted hover:border-ink-muted hover:text-ink focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-ink sm:px-3"
                  >
                    <span>Continue as Guest</span>
                  </button>
                </Show>
              </td>
              <td class="pt-6 align-top">
                <Show when={canPurchase(pro())}>
                  <button
                    type="button"
                    onClick={props.onBackToPro}
                    class="flex min-h-10 w-full max-w-40 items-center justify-center gap-2 rounded-full bg-ink px-2 py-2 text-center text-[11px] font-medium leading-4 text-surface hover:bg-ink/90 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-ink sm:px-3"
                  >
                    <span>Continue with Pro</span>
                  </button>
                </Show>
              </td>
            </tr>
          </tfoot>
        </table>
      </div>
    </section>
  );
}
