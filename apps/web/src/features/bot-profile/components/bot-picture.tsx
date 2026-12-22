import { PersonaAvatar } from '@app/features/agent-dms/components/persona-avatar';

/** The bot's round picture, filling its parent. Its name stands beside it. */
export function BotPicture(props: {
  id: string;
  name: string;
  avatarUrl?: string;
}) {
  return (
    <span
      class="block size-full overflow-hidden rounded-full"
      aria-hidden="true"
    >
      <PersonaAvatar
        botId={props.id}
        name={props.name}
        avatarUrl={props.avatarUrl}
        size="fill"
      />
    </span>
  );
}
