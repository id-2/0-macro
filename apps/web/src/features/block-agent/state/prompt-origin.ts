/**
 * What started a prompt, read from the `<m-agent-context>` block the harness
 * puts before it. The block is XML written for the model by
 * `composeAgentContextPrompt` in `@rox-one/lexical-core`; this reads back
 * the few facts a person needs: what called the agent, where, when, and where
 * to go to see it.
 */

import { t } from '@app/lib/i18n';
import { Result } from 'neverthrow';
import { match, P } from 'ts-pattern';

const parseJson = Result.fromThrowable(
  (text: string): unknown => JSON.parse(text),
  () => 'invalid json' as const
);

const OPEN = '<m-agent-context>';
const CLOSE = '</m-agent-context>';

/** Somewhere in the app a prompt came from. */
export type OriginDestination =
  | {
      kind: 'channel_message';
      channelId: string;
      messageId: string | undefined;
      threadId: string | undefined;
    }
  | { kind: 'document'; documentId: string; commentId: string | undefined }
  | { kind: 'project'; projectId: string; commentId: string | undefined }
  | { kind: 'crm_company'; companyId: string; commentId: string | undefined }
  | { kind: 'crm_contact'; contactId: string; commentId: string | undefined }
  | { kind: 'call'; callId: string }
  | { kind: 'task'; taskId: string }
  | { kind: 'routine'; routineId: string }
  | { kind: 'email_thread'; threadId: string }
  | { kind: 'agent_session'; sessionId: string }
  | { kind: 'external'; url: string };

/**
 * One line under the prompt: `{lead} {place} {tail}`, with `place` set
 * brighter.
 */
export type PromptOrigin = {
  lead: string;
  place: string | undefined;
  tail: string | undefined;
  destination: OriginDestination | undefined;
};

/** The context text of a prompt part, when the part opens with one. */
export function agentContextText(markdown: string): string | undefined {
  if (!markdown.startsWith(OPEN)) return undefined;
  const end = markdown.indexOf(CLOSE);
  if (end < 0) return undefined;
  const data = parseJson(markdown.slice(OPEN.length, end)).unwrapOr(undefined);
  if (
    typeof data === 'object' &&
    data !== null &&
    'text' in data &&
    typeof data.text === 'string'
  )
    return data.text;
  return undefined;
}

function children(element: Element, tag: string): Element[] {
  return [...element.children].filter((child) => child.tagName === tag);
}

function child(element: Element, tag: string): Element | undefined {
  return children(element, tag)[0];
}

function attribute(
  element: Element | undefined,
  name: string
): string | undefined {
  return element?.getAttribute(name) ?? undefined;
}

/** The message whose `marker` attribute is set, anywhere in `element`. */
function markedMessage(element: Element): Element | undefined {
  return [...element.getElementsByTagName('message')].find((message) =>
    [...message.attributes].some(
      (item) =>
        item.value === 'true' &&
        [
          'mentioned_you',
          'replied_to_you',
          'addressed_to_you',
          'wrote_to_you',
          'fired_routine',
        ].includes(item.name)
    )
  );
}

type Discussion = {
  /** Where, as a reader names it: `#eng`, `a comment on Launch plan`. */
  place: string;
  destination: OriginDestination | undefined;
};

/** The surface and message of a `<discussion>`. */
function readDiscussion(discussion: Element): Discussion | undefined {
  const message = markedMessage(discussion);
  const messageId = attribute(message, 'id');
  const sender = attribute(child(discussion, 'sender'), 'name');
  const surface = [...discussion.children].find((element) =>
    [
      'channel',
      'document',
      'project',
      'crm_company',
      'crm_contact',
      'call',
    ].includes(element.tagName)
  );
  if (!surface) return undefined;
  const id = attribute(surface, 'id') ?? '';
  const name = attribute(surface, 'name');
  const commentOn = (place: string | undefined) =>
    place ? t('agentOrigin.commentOn', { place }) : t('agentOrigin.comment');

  return match(surface.tagName)
    .with('channel', () => {
      const thread =
        message?.parentElement?.tagName === 'thread'
          ? attribute(message.parentElement, 'root')
          : undefined;
      return {
        place: name
          ? `#${name}`
          : sender
            ? t('agentOrigin.dmWith', { name: sender })
            : t('agentOrigin.dm'),
        destination: {
          kind: 'channel_message' as const,
          channelId: id,
          messageId,
          threadId: thread === messageId ? undefined : thread,
        },
      };
    })
    .with('document', () => ({
      place: commentOn(name),
      destination: {
        kind: 'document' as const,
        documentId: id,
        commentId: messageId,
      },
    }))
    .with('project', () => ({
      place: commentOn(name),
      destination: {
        kind: 'project' as const,
        projectId: id,
        commentId: messageId,
      },
    }))
    .with('crm_company', () => ({
      place: commentOn(name),
      destination: {
        kind: 'crm_company' as const,
        companyId: id,
        commentId: messageId,
      },
    }))
    .with('crm_contact', () => ({
      place: commentOn(name),
      destination: {
        kind: 'crm_contact' as const,
        contactId: id,
        commentId: messageId,
      },
    }))
    .with('call', () => ({
      place: t('agentOrigin.callChat', {
        title: attribute(surface, 'title') ?? t('agentOrigin.aCall'),
      }),
      destination: { kind: 'call' as const, callId: id },
    }))
    .otherwise(() => undefined);
}

/** `a/b` from a GitHub URL, or the URL itself. */
function repoName(url: string): string {
  const found = /github\.com\/([^/]+\/[^/?#]+)/.exec(url);
  return found ? found[1].replace(/\.git$/, '') : url;
}

/** Why a routine ran, after its name: `every weekday at 9:00`. */
type Firing = {
  tail: string | undefined;
  destination: OriginDestination | undefined;
};

function readFiring(trigger: Element): Firing {
  const scheduled = child(trigger, 'scheduled');
  if (scheduled) {
    const schedule = attribute(scheduled, 'schedule');
    return {
      tail: schedule ? `· ${lowerFirst(schedule)}` : undefined,
      destination: undefined,
    };
  }
  const manual = child(trigger, 'manual');
  if (manual)
    return {
      tail: t('agentOrigin.byHand'),
      destination: undefined,
    };
  const event = child(trigger, 'event');
  if (!event) return { tail: undefined, destination: undefined };

  const task = child(event, 'task');
  const taskTitle = attribute(task, 'title') ?? t('agentOrigin.aTask');
  const taskDestination = task
    ? { kind: 'task' as const, taskId: attribute(task, 'id') ?? '' }
    : undefined;
  const document = child(event, 'document');
  const documentName =
    attribute(document, 'name') ?? t('agentOrigin.aDocument');
  const documentDestination = document
    ? {
        kind: 'document' as const,
        documentId: attribute(document, 'id') ?? '',
        commentId: undefined,
      }
    : undefined;
  const discussion = child(event, 'discussion');
  const read = discussion ? readDiscussion(discussion) : undefined;
  const sender = discussion
    ? attribute(child(discussion, 'sender'), 'name')
    : undefined;
  const call = child(event, 'call');
  const callTitle = attribute(call, 'title') ?? t('agentOrigin.aCallStart');
  const callDestination = call
    ? { kind: 'call' as const, callId: attribute(call, 'id') ?? '' }
    : undefined;
  const email = child(event, 'email');
  const channel = child(event, 'channel');

  return match(attribute(event, 'type'))
    .with('document_created', () => ({
      tail: t('agentOrigin.documentCreated', { name: documentName }),
      destination: documentDestination,
    }))
    .with('document_updated', () => ({
      tail: t('agentOrigin.documentEdited', { name: documentName }),
      destination: documentDestination,
    }))
    .with('document_deleted', () => ({
      tail: t('agentOrigin.documentDeleted', { name: documentName }),
      destination: undefined,
    }))
    .with('task_created', () => ({
      tail: t('agentOrigin.taskCreated', { title: taskTitle }),
      destination: taskDestination,
    }))
    .with(P.union('task_status_changed', 'task_priority_changed'), () => {
      const to = attribute(child(event, 'change'), 'to');
      return {
        tail: to
          ? t('agentOrigin.taskMoved', { title: taskTitle, status: to })
          : t('agentOrigin.taskChanged', { title: taskTitle }),
        destination: taskDestination,
      };
    })
    .with('task_property_changed', () => ({
      tail: t('agentOrigin.taskChanged', { title: taskTitle }),
      destination: taskDestination,
    }))
    .with('task_due', () => ({
      tail: t('agentOrigin.taskDue', { title: taskTitle }),
      destination: taskDestination,
    }))
    .with('task_starting', () => ({
      tail: t('agentOrigin.taskStarts', { title: taskTitle }),
      destination: taskDestination,
    }))
    .with(P.union('email_received', 'email_labeled'), (type) => {
      const from = attribute(email, 'from');
      const labeled = type === 'email_labeled';
      return {
        tail: from
          ? labeled
            ? t('agentOrigin.labeledEmailFrom', { name: senderName(from) })
            : t('agentOrigin.emailFrom', { name: senderName(from) })
          : labeled
            ? t('agentOrigin.emailLabeled')
            : t('agentOrigin.emailReceived'),
        destination: email
          ? {
              kind: 'email_thread' as const,
              threadId: attribute(email, 'thread') ?? '',
            }
          : undefined,
      };
    })
    .with('channel_created', () => {
      const name = attribute(channel, 'name');
      return {
        tail: name
          ? t('agentOrigin.namedChannelCreated', { name })
          : t('agentOrigin.channelCreated'),
        destination: channel
          ? {
              kind: 'channel_message' as const,
              channelId: attribute(channel, 'id') ?? '',
              messageId: undefined,
              threadId: undefined,
            }
          : undefined,
      };
    })
    .with(
      P.union(
        'channel_message_posted',
        'channel_mentioned',
        'channel_message_patched'
      ),
      (type) => {
        const what = match(type)
          .with('channel_message_posted', () => t('agentOrigin.message'))
          .with('channel_mentioned', () => t('agentOrigin.mention'))
          .with('channel_message_patched', () => t('agentOrigin.edit'))
          .exhaustive();
        return {
          tail: read
            ? t('agentOrigin.whatIn', { what, place: read.place })
            : `· ${what}`,
          destination: read?.destination,
        };
      }
    )
    .with('channel_message_attachment_created', () => ({
      tail: sender
        ? t('agentOrigin.fileFrom', { name: sender })
        : t('agentOrigin.fileShared'),
      destination: read?.destination,
    }))
    .with('call_started', () => ({
      tail: t('agentOrigin.callStarted', { title: callTitle }),
      destination: callDestination,
    }))
    .with('call_ended', () => ({
      tail: t('agentOrigin.callEnded', { title: callTitle }),
      destination: callDestination,
    }))
    .with('github', () => {
      const delivery = child(event, 'github');
      const name = [attribute(delivery, 'event'), attribute(delivery, 'action')]
        .filter(Boolean)
        .join(' ');
      const repository = attribute(delivery, 'repository');
      return {
        tail: repository
          ? t('agentOrigin.githubIn', { event: name, repository })
          : `· GitHub ${name}`,
        destination: undefined,
      };
    })
    .otherwise(() => ({ tail: undefined, destination: undefined }));
}

/** `Acme Billing` from `Acme Billing <billing@acme.test>`. */
function senderName(from: string): string {
  return from.replace(/\s*<[^>]*>\s*$/, '').trim() || from;
}

function lowerFirst(text: string): string {
  return text.charAt(0).toLowerCase() + text.slice(1);
}

/**
 * Where a prompt came from, or `undefined` when its context names no trigger
 * (a prompt typed in the session itself, or older unstructured context).
 */
export function promptOrigin(contextText: string): PromptOrigin | undefined {
  const parsed = new DOMParser().parseFromString(
    `<context>${contextText}</context>`,
    'application/xml'
  );
  if (parsed.getElementsByTagName('parsererror').length > 0) return undefined;
  const trigger = child(parsed.documentElement, 'trigger');
  if (!trigger) return undefined;
  const discussion = child(trigger, 'discussion');

  const fromDiscussion = (lead: string, tail?: string) => {
    const read = discussion ? readDiscussion(discussion) : undefined;
    return {
      lead,
      place: read?.place,
      tail,
      destination: read?.destination,
    };
  };

  // An agent that asked on a person's behalf names both, ahead of the place.
  const request = discussion && child(discussion, 'agent_request');
  const asker = discussion && attribute(child(discussion, 'sender'), 'name');
  const person = attribute(request && child(request, 'on_behalf_of'), 'name');
  const agentLead =
    request && asker && person ? { agent: asker, person } : undefined;

  return match(attribute(trigger, 'kind'))
    .with('mentioned', () =>
      fromDiscussion(
        agentLead
          ? t('agentOrigin.startedBy', agentLead)
          : t('agentOrigin.viaMention')
      )
    )
    .with('follow_up', () =>
      agentLead
        ? fromDiscussion(t('agentOrigin.askedBy', agentLead))
        : match(attribute(trigger, 'addressed_by'))
            .with('explicit_reply', () =>
              fromDiscussion(t('agentOrigin.viaReply'))
            )
            .with('inferred', () =>
              fromDiscussion(
                t('agentOrigin.viaMessage'),
                t('agentOrigin.inferred')
              )
            )
            .otherwise(() => fromDiscussion(t('agentOrigin.viaMention')))
    )
    .with('conversation', () => fromDiscussion(t('agentOrigin.viaMessage')))
    .with('task_assigned', () => {
      const task = child(trigger, 'task');
      const assigned = child(trigger, 'assigned');
      const by = attribute(assigned, 'by');
      return {
        lead: t('agentOrigin.viaTask'),
        place: attribute(task, 'title'),
        tail: by ? t('agentOrigin.fromPerson', { name: by }) : undefined,
        destination: task
          ? { kind: 'task' as const, taskId: attribute(task, 'id') ?? '' }
          : undefined,
      };
    })
    .with('requested', () => {
      const requested = child(trigger, 'requested');
      const repo = attribute(requested, 'repo');
      return {
        lead: repo
          ? t('agentOrigin.viaComposerIn')
          : t('agentOrigin.viaComposer'),
        place: repo ? repoName(repo) : undefined,
        tail: undefined,
        destination: repo
          ? { kind: 'external' as const, url: repo }
          : undefined,
      };
    })
    .with('dispatched', () => {
      const dispatched = child(trigger, 'dispatched');
      const by = attribute(dispatched, 'by');
      const session = attribute(dispatched, 'from_session');
      return {
        lead: t('agentOrigin.viaHandoff'),
        place: t('agentOrigin.anotherAgent'),
        tail: by ? t('agentOrigin.forPerson', { name: by }) : undefined,
        destination: session
          ? { kind: 'agent_session' as const, sessionId: session }
          : undefined,
      };
    })
    .with('routine', () => {
      const routine = child(trigger, 'routine');
      const firing = readFiring(trigger);
      const routineId = attribute(routine, 'id');
      return {
        lead: t('agentOrigin.viaRoutine'),
        place: attribute(routine, 'name'),
        tail: firing.tail,
        destination:
          firing.destination ??
          (routineId ? { kind: 'routine' as const, routineId } : undefined),
      };
    })
    .otherwise(() => undefined);
}
