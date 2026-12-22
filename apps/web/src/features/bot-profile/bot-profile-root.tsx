import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { Show } from 'solid-js';
import { useBotProfile } from './context/bot-profile-context';
import {
  createProfileScreen,
  type ProfileLocation,
} from './primitives/profile-screen';
import { BotProfileView } from './views/bot-profile-view';
import { MobileBotProfileView } from './views/mobile/bot-profile-view';

/** The profile's entry: shared state above the one device switch. */
export function BotProfileRoot(props: { location: ProfileLocation }) {
  const screen = createProfileScreen(useBotProfile(), props.location);

  return (
    <Show
      // ast-grep-ignore: tsx-no-device-composition -- FE-70 view entry: single device switch between desktop BotProfileView and MobileBotProfileView.
      when={isTouchDevice()}
      fallback={<BotProfileView screen={screen} />}
    >
      <MobileBotProfileView screen={screen} />
    </Show>
  );
}
