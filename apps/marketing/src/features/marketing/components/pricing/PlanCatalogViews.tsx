import ArrowRight from '@icon/system/regular/arrow-right.svg';
import Check from '@icon/system/regular/check.svg';
import Minus from '@icon/system/regular/minus.svg';
import { For, Show } from 'solid-js';
import {
  ctaHref,
  demoHref,
  handleCtaClick,
  handleDemoClick,
} from '../../../../app/utils/utilCta';
import {
  type CatalogPlan,
  canPurchase,
  PLAN_UNAVAILABLE,
  type PlanCatalog,
  type PlanValue,
  planPriceLabel,
  planValueLabel,
} from '../../core/plan-catalog';

function PlanCard(props: { plan: CatalogPlan }) {
  const price = () => planPriceLabel(props.plan);
  const available = () => props.plan.availability === 'available';
  // A note may name an offer, such as free days, so it needs a known price.
  const note = () => {
    if (!available()) return PLAN_UNAVAILABLE;
    return canPurchase(props.plan) ? props.plan.note : undefined;
  };
  return (
    <article
      class="pricing-plan"
      data-plan={props.plan.id}
      aria-labelledby={`pricing-plan-${props.plan.id}`}
    >
      <div class="pricing-plan-name">
        <h2 id={`pricing-plan-${props.plan.id}`}>{props.plan.name}</h2>
        <Show when={note()}>{(text) => <p>{text()}</p>}</Show>
        <Show when={props.plan.service}>
          {(service) => <p class="pricing-plan-service">{service()}</p>}
        </Show>
      </div>
      <div
        class="pricing-plan-price"
        data-price-status={props.plan.price.status}
      >
        <strong>{price().amount}</strong>
        <Show when={price().terms}>
          <span>{price().terms}</span>
        </Show>
      </div>
      <ul>
        <For each={props.plan.features}>{(feature) => <li>{feature}</li>}</For>
      </ul>
      <div class="pricing-plan-actions">
        <Show when={canPurchase(props.plan)}>
          <a
            class={`pricing-plan-cta ${props.plan.id === 'pro' ? 'site-nav-start' : ''}`}
            href={ctaHref()}
            onClick={(event) => handleCtaClick(event, props.plan.event)}
          >
            {props.plan.cta}
            <ArrowRight aria-hidden="true" />
          </a>
        </Show>
        <Show when={available() && props.plan.service === 'White-glove'}>
          <a
            class="pricing-plan-sales"
            href={demoHref()}
            onClick={() =>
              handleDemoClick(`pricing_${props.plan.id}_talk_to_sales`)
            }
          >
            Talk to sales
          </a>
        </Show>
      </div>
    </article>
  );
}

export function PlanCards(props: { catalog: PlanCatalog }) {
  return (
    <For each={props.catalog.plans}>{(plan) => <PlanCard plan={plan} />}</For>
  );
}

function MatrixValue(props: { value: PlanValue | undefined }) {
  return (
    <Show
      when={typeof props.value === 'boolean'}
      fallback={planValueLabel(props.value)}
    >
      <Show
        when={props.value}
        fallback={<Minus role="img" aria-label={planValueLabel(false)} />}
      >
        <Check role="img" aria-label={planValueLabel(true)} />
      </Show>
    </Show>
  );
}

const NAMES = new Intl.ListFormat('en-US', { type: 'conjunction' });

export function PlanMatrix(props: { catalog: PlanCatalog }) {
  return (
    <details class="pricing-comparison">
      <summary>
        <span>Compare every plan</span>
        <span class="pricing-disclosure-mark" aria-hidden="true">
          +
        </span>
      </summary>
      {/* Scrolls sideways on phones; focusable so the keyboard can scroll it. */}
      <section
        class="pricing-comparison-scroll"
        aria-label="Plan comparison table"
        tabindex="0"
      >
        <table>
          <caption class="pricing-visually-hidden">
            {`${NAMES.format(props.catalog.plans.map((plan) => plan.name))} plan comparison`}
          </caption>
          <thead>
            <tr>
              <th scope="col">Plan details</th>
              <For each={props.catalog.plans}>
                {(plan) => (
                  <th scope="col" data-plan={plan.id}>
                    {plan.name}
                    <Show when={plan.availability === 'unavailable'}>
                      <span class="pricing-comparison-unavailable">
                        {PLAN_UNAVAILABLE}
                      </span>
                    </Show>
                  </th>
                )}
              </For>
            </tr>
          </thead>
          <For each={props.catalog.groups}>
            {(group) => (
              <tbody>
                <tr class="pricing-comparison-group">
                  <th colSpan={props.catalog.plans.length + 1} scope="colgroup">
                    <span>{group.name}</span>
                  </th>
                </tr>
                <For each={group.rows}>
                  {(row) => (
                    <tr data-row={row.id}>
                      <th scope="row">{row.label}</th>
                      <For each={props.catalog.plans}>
                        {(plan) => (
                          <td>
                            <MatrixValue value={row.values[plan.id]} />
                          </td>
                        )}
                      </For>
                    </tr>
                  )}
                </For>
              </tbody>
            )}
          </For>
        </table>
      </section>
    </details>
  );
}
