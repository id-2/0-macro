/**
 * The providers a Rox cloud session's conversation is sent to, read from the
 * description the in-memory runtime writes (`Placement::describe` in
 * `agent_inmem`). Undefined for any other runtime's description.
 */
export function placementRecipients(description: string): string | undefined {
  if (!description.startsWith('Runs in Rox cloud on ')) return undefined;
  const recipients = / Sent to: (.+?)\. History is kept/.exec(description)?.[1];
  return recipients
    ?.split(', ')
    .filter((name) => name !== 'routing_classifier')
    .join(', ');
}
