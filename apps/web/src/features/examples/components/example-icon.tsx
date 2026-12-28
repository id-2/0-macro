import BooksIcon from '@icon/system/regular/book-open.svg';
import ReplyIcon from '@icon/system/regular/chats-circle.svg';
import EnvelopeIcon from '@icon/system/regular/envelope-simple.svg';
import PlanIcon from '@icon/system/regular/flag.svg';
import TasksIcon from '@icon/system/regular/list-checks.svg';
import SessionsIcon from '@icon/system/regular/robot.svg';
import BriefIcon from '@icon/system/regular/sun.svg';
import HandbookIcon from '@icon/system/regular/users-three.svg';
import { cn } from '@ui';
import { Dynamic } from 'solid-js/web';
import { match } from 'ts-pattern';
import type { ExampleId } from '../core/catalog';

function exampleLook(id: ExampleId) {
  return match(id)
    .with('project-with-tasks', () => ({ icon: TasksIcon, tint: 'text-green' }))
    .with('knowledge-base', () => ({ icon: BooksIcon, tint: 'text-cyan' }))
    .with('agent-sessions-review', () => ({
      icon: SessionsIcon,
      tint: 'text-purple',
    }))
    .with('project-plan', () => ({ icon: PlanIcon, tint: 'text-orange' }))
    .with('handbook', () => ({ icon: HandbookIcon, tint: 'text-pink' }))
    .with('daily-brief', () => ({ icon: BriefIcon, tint: 'text-yellow' }))
    .with('mail-brief', () => ({ icon: EnvelopeIcon, tint: 'text-blue' }))
    .with('reply-preparation', () => ({ icon: ReplyIcon, tint: 'text-red' }))
    .exhaustive();
}

export function ExampleIcon(props: { id: ExampleId }) {
  return (
    <Dynamic
      component={exampleLook(props.id).icon}
      class={cn('size-5 shrink-0', exampleLook(props.id).tint)}
      aria-hidden="true"
    />
  );
}
