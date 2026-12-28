import { ContinueButton } from '../flow/shared';
import { FeatureOverview } from './FeatureOverview';

export function VisionStep(props: {
  onContinue: (features: string[]) => void;
}) {
  return <FeatureOverview onContinue={props.onContinue} />;
}

export function SecurityStep(props: { onContinue: () => void }) {
  return (
    <div class="mx-auto flex w-full max-w-lg flex-col items-center py-2 text-center sm:py-4">
      <h1
        tabindex="-1"
        class="font-[family-name:var(--site-heading-font)] text-[30px] font-normal leading-[1.2] tracking-[-.025em] outline-none [text-wrap:balance] sm:text-[36px]"
      >
        A workspace built to earn your trust.
      </h1>
      <p class="mb-6 mt-5 max-w-[440px] font-[Inter_Variable] text-sm font-normal leading-6 text-ink-muted sm:text-[15px] [text-wrap:balance]">
        We don’t sell your data or train AI on it. Our agreements with OpenAI
        and Anthropic ensure zero data retention. Review permissions and
        disconnect anytime.
      </p>
      <ContinueButton label="Continue" onClick={props.onContinue} />
    </div>
  );
}
