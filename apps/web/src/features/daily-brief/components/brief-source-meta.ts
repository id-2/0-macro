import type { TranslationKey } from '@app/lib/i18n';
import BlueprintIcon from '@icon/system/regular/blueprint.svg';
import BuildingsIcon from '@icon/system/regular/buildings.svg';
import CalendarBlankIcon from '@icon/system/regular/calendar-blank.svg';
import ChatsCircleIcon from '@icon/system/regular/chats-circle.svg';
import EnvelopeIcon from '@icon/system/regular/envelope.svg';
import FolderSimpleIcon from '@icon/system/regular/folder-simple.svg';
import GitPullRequestIcon from '@icon/system/regular/git-pull-request.svg';
import ListChecksIcon from '@icon/system/regular/list-checks.svg';
import PhoneCallIcon from '@icon/system/regular/phone-call.svg';
import PlugIcon from '@icon/system/regular/plug.svg';
import AgentIcon from '@icon/system/regular/sparkle.svg';
import type { Component } from 'solid-js';
import type { BriefSourceId } from '../core/brief';

type SourceMeta = {
  /** The name the section has in the app's navigation. */
  title: TranslationKey;
  icon: Component<{ class?: string }>;
};

export const BRIEF_SOURCE_META: Record<BriefSourceId, SourceMeta> = {
  tasks: { title: 'dailyBrief.tasks', icon: ListChecksIcon },
  meetings: { title: 'dailyBrief.meetings', icon: CalendarBlankIcon },
  mail: { title: 'dailyBrief.mail', icon: EnvelopeIcon },
  channels: { title: 'dailyBrief.channels', icon: ChatsCircleIcon },
  external: { title: 'dailyBrief.external', icon: PlugIcon },
  agents: { title: 'dailyBrief.agents', icon: AgentIcon },
  reviews: { title: 'dailyBrief.reviews', icon: GitPullRequestIcon },
  calls: { title: 'dailyBrief.calls', icon: PhoneCallIcon },
  documents: { title: 'dailyBrief.documents', icon: FolderSimpleIcon },
  projects: { title: 'dailyBrief.projects', icon: BlueprintIcon },
  crm: { title: 'dailyBrief.crm', icon: BuildingsIcon },
};
