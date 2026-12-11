import { OnboardingShell } from '@app/features/onboarding/components/onboarding-shell';
import { RoxMark } from '@core/component/RoxMark';
import { displayName } from '@core/constant/brand';
import { type JSX, Show } from 'solid-js';
import { entryCopy } from './entry-copy';

/** The centered sign-in card, always rendered in light Lapis with Inter Light (R-00..R-12). */
export function LoginCard(props: {
  /** The header yields to the on-screen keyboard on phones. */
  compact: boolean;
  /** The agent signup page names what it creates. */
  agentSignup?: boolean;
  children: JSX.Element;
}) {
  const copy = () => entryCopy();
  return (
    <OnboardingShell forceLapis>
      <div class="mx-auto flex w-full max-w-sm flex-col items-center text-center">
        <Show when={!props.compact}>
          <div
            aria-hidden="true"
            class="size-20 overflow-hidden rounded-[22px] bg-white shadow-[0_8px_24px_-12px_rgba(35,43,53,0.22)]"
          >
            <RoxMark cover fetchpriority="high" class="size-full" />
          </div>
          <h1
            tabindex="-1"
            translate="no"
            class="mt-8 font-['Inter',sans-serif] text-[26px] font-light not-italic leading-[1.2] tracking-[-0.02em] text-ink outline-none sm:whitespace-nowrap sm:text-[30px]"
          >
            {props.agentSignup
              ? copy().agentTitle
              : copy().welcome(displayName)}
          </h1>
          <p
            translate="no"
            class="mt-4 max-w-[384px] text-balance font-['Inter',sans-serif] text-[11px] font-light not-italic leading-[1.45] tracking-[-0.005em] text-ink-muted"
          >
            {props.agentSignup ? copy().agentSubtitle : copy().tagline}
          </p>
        </Show>
        <div
          class={props.compact ? 'w-full text-left' : 'mt-9 w-full text-left'}
        >
          {props.children}
        </div>
      </div>
    </OnboardingShell>
  );
}
