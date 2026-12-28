import { t } from '@app/lib/i18n';
import { Item } from '@ui';

export function ParticipantsEmptyState(props: { searchQuery: string }) {
  return (
    <Item role="status">
      <Item.Content>
        <Item.Description>
          {props.searchQuery.trim().length > 0
            ? t('channelView.noParticipantsMatch', { query: props.searchQuery })
            : t('channelView.noParticipants')}
        </Item.Description>
      </Item.Content>
    </Item>
  );
}
