import type { TranslationKey } from '@app/lib/i18n';
import AddressBookIcon from '@icon/system/regular/address-book.svg';
import CalendarIcon from '@icon/system/regular/calendar-blank.svg';
import ChatsIcon from '@icon/system/regular/chats-circle.svg';
import CheckIcon from '@icon/system/regular/check-square.svg';
import ChecksIcon from '@icon/system/regular/checks.svg';
import DatabaseIcon from '@icon/system/regular/database.svg';
import EnvelopeIcon from '@icon/system/regular/envelope.svg';
import FileIcon from '@icon/system/regular/file-text.svg';
import KeyboardIcon from '@icon/system/regular/keyboard.svg';
import NewspaperIcon from '@icon/system/regular/newspaper.svg';
import PulseIcon from '@icon/system/regular/pulse.svg';
import PushPinIcon from '@icon/system/regular/push-pin.svg';
import RobotIcon from '@icon/system/regular/robot.svg';
import SparkleIcon from '@icon/system/regular/sparkle.svg';
import UsersIcon from '@icon/system/regular/users.svg';
import VideoIcon from '@icon/system/regular/video-camera.svg';
import type { Component, JSX } from 'solid-js';
import type { HomeWidgetId, HomeWidgetSpan } from './types';

export type HomeWidgetMeta = {
  id: HomeWidgetId;
  title: TranslationKey;
  /** What the widget shows, whose data it is and in what order. */
  hint: TranslationKey;
  icon: Component<JSX.SvgSVGAttributes<SVGSVGElement>>;
  defaultSpan: HomeWidgetSpan;
  defaultEnabled: boolean;
};

export const HOME_WIDGET_SPANS: readonly HomeWidgetSpan[] = [
  '1/3',
  '1/2',
  '2/3',
  'full',
];

export const HOME_WIDGET_CATALOG: readonly HomeWidgetMeta[] = [
  {
    id: 'mac-status',
    title: 'home.statusTitle',
    hint: 'home.statusHint',
    icon: PulseIcon,
    defaultSpan: 'full',
    defaultEnabled: true,
  },
  {
    id: 'ask-rox',
    title: 'home.askTitle',
    hint: 'home.askHint',
    icon: SparkleIcon,
    defaultSpan: '2/3',
    defaultEnabled: true,
  },
  {
    id: 'recent-sessions',
    title: 'home.sessionsTitle',
    hint: 'home.sessionsHint',
    icon: RobotIcon,
    defaultSpan: '1/3',
    defaultEnabled: true,
  },
  {
    id: 'my-tasks',
    title: 'home.tasksTitle',
    hint: 'home.tasksOpenHint',
    icon: CheckIcon,
    defaultSpan: '1/2',
    defaultEnabled: true,
  },
  {
    id: 'team-chats',
    title: 'home.chatsTitle',
    hint: 'home.chatsHint',
    icon: ChatsIcon,
    defaultSpan: '1/2',
    defaultEnabled: true,
  },
  {
    id: 'drive-pinned',
    title: 'home.pinsTitle',
    hint: 'home.pinsHint',
    icon: PushPinIcon,
    defaultSpan: '1/2',
    defaultEnabled: true,
  },
  {
    id: 'agents-mail',
    title: 'home.agentsMailTitle',
    hint: 'home.agentsMailHint',
    icon: EnvelopeIcon,
    defaultSpan: '1/2',
    defaultEnabled: true,
  },
  {
    id: 'shortcuts',
    title: 'home.shortcutsTitle',
    hint: 'home.shortcutsHint',
    icon: KeyboardIcon,
    defaultSpan: '1/3',
    defaultEnabled: true,
  },
  {
    id: 'video-lessons',
    title: 'home.videosTitle',
    hint: 'home.videosHint',
    icon: VideoIcon,
    defaultSpan: '2/3',
    defaultEnabled: true,
  },
  {
    id: 'drive-recent',
    title: 'home.recentFilesTitle',
    hint: 'home.recentFilesHint',
    icon: FileIcon,
    defaultSpan: '1/2',
    defaultEnabled: false,
  },
  {
    id: 'pinned-bases',
    title: 'home.basesTitle',
    hint: 'home.basesHint',
    icon: DatabaseIcon,
    defaultSpan: '1/3',
    defaultEnabled: false,
  },
  {
    id: 'crm-pipeline',
    title: 'home.crmTitle',
    hint: 'home.crmHint',
    icon: AddressBookIcon,
    defaultSpan: '1/3',
    defaultEnabled: false,
  },
  {
    id: 'today-calendar',
    title: 'home.meetingsTitle',
    hint: 'home.meetingsHint',
    icon: CalendarIcon,
    defaultSpan: '1/3',
    defaultEnabled: false,
  },
  {
    id: 'feed',
    title: 'home.feedTitle',
    hint: 'home.feedHint',
    icon: NewspaperIcon,
    defaultSpan: '1/2',
    defaultEnabled: false,
  },
  {
    id: 'mail-assistant',
    title: 'homeWidgets.mailTitle',
    hint: 'homeWidgets.mailHint',
    icon: EnvelopeIcon,
    defaultSpan: '1/2',
    defaultEnabled: false,
  },
  {
    id: 'session-review',
    title: 'homeWidgets.sessionsTitle',
    hint: 'homeWidgets.sessionsHint',
    icon: ChecksIcon,
    defaultSpan: '1/2',
    defaultEnabled: false,
  },
  {
    id: 'team-online',
    title: 'home.teamOnlineTitle',
    hint: 'home.teamOnlineHint',
    icon: UsersIcon,
    defaultSpan: '1/3',
    defaultEnabled: false,
  },
];

export const HOME_WIDGET_META_MAP = Object.fromEntries(
  HOME_WIDGET_CATALOG.map((meta) => [meta.id, meta])
) as Record<HomeWidgetId, HomeWidgetMeta>;
