import { useSupportViewer } from '@app/features/support-desk/primitives/support-access';
import { useSplitLayout } from '@components/app/split-layout/layout';

/**
 * The person's support channel, and how to open it. The server names it, so
 * no channel name is guessed here. Absent while unknown, while support is
 * switched off, and for those who answer as support.
 */
export function createSupportLink() {
  const viewer = useSupportViewer();
  const { openWithSplit } = useSplitLayout();

  return {
    channelId: () => viewer()?.channelId ?? undefined,
    open: (id: string) => {
      openWithSplit({ type: 'channel', id }, { activate: true });
    },
  };
}
