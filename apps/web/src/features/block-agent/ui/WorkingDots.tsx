import { Spinner } from '@ui/components/Spinner';

/** Preserve the 13px slot shared by the live transcript and the session rail. */
export function WorkingDots() {
  return (
    <Spinner
      motion="thinking"
      decorative
      class="size-[13px] shrink-0 text-ink-muted"
    />
  );
}
