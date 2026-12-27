import { t } from '@app/lib/i18n';

/**
 * A group chat's name, short enough for one line. A group chat is a private
 * channel; one nobody named is called after everyone else in it, which can run
 * to a dozen names, so a list of more than three keeps the first two and
 * counts the rest. Shorter names, and names people chose, stay as they are.
 */
export function groupChatName(name: string) {
  const people = name.split(', ');
  const [first, second] = people;
  if (people.length <= 3 || !first || !second) return name;
  return t('notificationText.listMore', {
    first,
    second,
    count: people.length - 2,
  });
}

/**
 * Whether a private channel goes by its people rather than a chosen name. The
 * client can't see whether a name was chosen, so a comma-separated list is
 * read as people: such a chat isn't a "#channel".
 */
export function isNamedForPeople(name: string) {
  return name.includes(', ');
}

/** What a list calls a channel whose name it cannot read. */
export const UNKNOWN_CHANNEL_NAME = 'Unknown channel';

/** How a list names a channel: a group chat's name is shortened. */
export function channelListName(channel: {
  name: string;
  channelType?: string;
}) {
  return channel.channelType === 'private'
    ? groupChatName(channel.name)
    : channel.name;
}
