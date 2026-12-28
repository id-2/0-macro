import Crm from '@icon/system/regular/buildings.svg';
import Calendar from '@icon/system/regular/calendar-blank.svg';
import Chat from '@icon/system/regular/chats-circle.svg';
import Form from '@icon/system/regular/clipboard-text.svg';
import Routine from '@icon/system/regular/clock-clockwise.svg';
import Code from '@icon/system/regular/code.svg';
import Database from '@icon/system/regular/database.svg';
import Mail from '@icon/system/regular/envelope.svg';
import Doc from '@icon/system/regular/file-text.svg';
import Drive from '@icon/system/regular/folder-simple.svg';
import Link from '@icon/system/regular/graph.svg';
import Help from '@icon/system/regular/info.svg';
import Task from '@icon/system/regular/list-checks.svg';
import Lock from '@icon/system/regular/lock-key.svg';
import Search from '@icon/system/regular/magnifying-glass.svg';
import Call from '@icon/system/regular/phone-call.svg';
import Connect from '@icon/system/regular/plugs-connected.svg';
import Start from '@icon/system/regular/rocket.svg';
import Canvas from '@icon/system/regular/shapes.svg';
import Agent from '@icon/system/regular/sparkle.svg';
import Table from '@icon/system/regular/table.svg';
import Team from '@icon/system/regular/users-three.svg';
import type { Component, JSX } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import type { SiteIconName } from '../core/site-links';

const ICONS: Record<
  SiteIconName,
  Component<JSX.SvgSVGAttributes<SVGSVGElement>>
> = {
  agent: Agent,
  calendar: Calendar,
  call: Call,
  canvas: Canvas,
  chat: Chat,
  code: Code,
  connect: Connect,
  crm: Crm,
  database: Database,
  doc: Doc,
  drive: Drive,
  form: Form,
  help: Help,
  link: Link,
  lock: Lock,
  mail: Mail,
  routine: Routine,
  search: Search,
  start: Start,
  table: Table,
  task: Task,
  team: Team,
};

/** The website's line icons, always decorative: the text beside them names them. */
export function SiteIcon(props: { name: SiteIconName; size?: number }) {
  return (
    <Dynamic
      component={ICONS[props.name]}
      width={props.size ?? 20}
      height={props.size ?? 20}
      style={{ flex: 'none' }}
      aria-hidden="true"
    />
  );
}
