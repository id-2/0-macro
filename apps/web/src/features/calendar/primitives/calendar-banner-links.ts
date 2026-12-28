import {
  type Accessor,
  createRenderEffect,
  createSignal,
  onCleanup,
} from 'solid-js';

const [claims, setClaims] = createSignal<readonly { linkId?: string }[]>([]);

/** Whether the calendar view's setup banner is on screen. */
export const calendarBannerShown = () => claims().length > 0;

/**
 * Inboxes whose repair the calendar view's banner offers right now. Prompts
 * elsewhere that would ask for the same thing stay out of its way.
 */
export const calendarBannerLinkIds = (): string[] =>
  claims().flatMap((claim) => claim.linkId ?? []);

/** Registers a banner for as long as it shows and its owner lives. */
export function claimCalendarBanner(
  shown: Accessor<boolean>,
  linkId: Accessor<string | undefined>
): void {
  createRenderEffect(() => {
    if (!shown()) return;
    const claim = { linkId: linkId() };
    setClaims((current) => [...current, claim]);
    onCleanup(() =>
      setClaims((current) => current.filter((other) => other !== claim))
    );
  });
}
