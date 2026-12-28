import Check from '@icon/system/regular/check.svg';
import Clock from '@icon/system/regular/clock-clockwise.svg';
import { For, type JSX, Show } from 'solid-js';
import type { SiteIconName } from '../../core/site-links';
import { SiteIcon } from '../SiteIcon';

/* Drawn pieces of the product for the home page. Each is one picture with one
   text alternative: nothing inside can be pressed. */

function Avatar(props: { letter: string; tone?: 'green' }) {
  return (
    <span class="rx-avatar" data-tone={props.tone}>
      {props.letter}
    </span>
  );
}

function AgentAvatar() {
  return (
    <span class="rx-avatar" data-tone="agent">
      <SiteIcon name="agent" size={16} />
    </span>
  );
}

const AGENT_STEPS = [
  { text: 'Прочитал расшифровку звонка', note: '32 мин', done: true },
  { text: 'Нашёл договорённости', note: '4', done: true },
  { text: 'Создал задачи с ответственными', note: '4', done: true },
  {
    text: 'Письмо клиенту ждёт вашего решения',
    note: 'черновик',
    done: false,
  },
] as const;

export function AgentFragment() {
  return (
    <div
      class="rx-agent"
      role="img"
      aria-label="Просьба агенту: собрать договорённости из звонка и разложить по задачам. Агент создал четыре задачи, а письмо клиенту оставил на решение человека."
    >
      <div class="rx-agent-ask">
        Собери договорённости из звонка с клиентом и разложи по задачам
      </div>
      <div class="rx-agent-run">
        <div class="rx-agent-name">
          <SiteIcon name="agent" size={18} />
          Агент Rox
        </div>
        <For each={AGENT_STEPS}>
          {(step) => (
            <div class="rx-agent-step" data-done={step.done}>
              <Show
                when={step.done}
                fallback={<Clock width="18" height="18" />}
              >
                <Check width="18" height="18" />
              </Show>
              <span>{step.text}</span>
              <small>{step.note}</small>
            </div>
          )}
        </For>
        <div class="rx-agent-choice">
          <span>Проверить письмо</span>
          <span>Отклонить</span>
        </div>
      </div>
    </div>
  );
}

const LETTERS: readonly {
  from: string;
  subject: string;
  time: string;
  unread?: boolean;
  waiting?: boolean;
}[] = [
  {
    from: 'Анна',
    subject: 'Правки к договору, пункты 3 и 7',
    time: '9:41',
    unread: true,
    waiting: true,
  },
  {
    from: 'Илья',
    subject: 'Счёт за декабрь во вложении',
    time: '9:12',
    unread: true,
  },
  { from: 'Марина', subject: 'Перенесём встречу на четверг?', time: 'вчера' },
  { from: 'Олег', subject: 'Макеты для запуска', time: 'вчера' },
];

export function MailFragment() {
  return (
    <div
      class="rx-window"
      role="img"
      aria-label="Почта: четыре письма во вкладке «Важное», одно ждёт ответа."
    >
      <div class="rx-window-head">
        <span>Важное</span>
        <span class="rx-dim">Остальное</span>
      </div>
      <For each={LETTERS}>
        {(letter) => (
          <div class="rx-row">
            <Avatar letter={letter.from[0]} />
            <div class="rx-row-text">
              <div data-strong={!!letter.unread}>
                {letter.from}
                <Show when={letter.waiting}>
                  <span class="rx-chip">ждёт ответа</span>
                </Show>
              </div>
              <div class="rx-row-second">{letter.subject}</div>
            </div>
            <small>{letter.time}</small>
          </div>
        )}
      </For>
    </div>
  );
}

const TASKS = [
  {
    title: 'Согласовать правки',
    who: 'А',
    day: 'сегодня',
    state: 'run',
  },
  { title: 'Сводка по звонку', who: 'agent', day: 'сегодня', state: 'run' },
  { title: 'Обновить смету', who: 'И', day: 'чт', state: 'new' },
  { title: 'Проверить оплату', who: 'М', day: 'пн', state: 'done' },
] as const;

export function TaskFragment() {
  return (
    <div
      class="rx-window"
      role="img"
      aria-label="Задачи проекта «Запуск»: одну из четырёх выполняет агент, остальные люди."
    >
      <div class="rx-window-head">
        <span>
          Запуск <span class="rx-dim">4 задачи</span>
        </span>
      </div>
      <For each={TASKS}>
        {(task) => (
          <div class="rx-row" data-state={task.state}>
            <span class="rx-task-mark">
              <Show when={task.state === 'done'}>
                <Check width="14" height="14" />
              </Show>
            </span>
            <span class="rx-row-text">{task.title}</span>
            <Show
              when={task.who === 'agent'}
              fallback={<Avatar letter={task.who} />}
            >
              <AgentAvatar />
            </Show>
            <small class="rx-row-day">{task.day}</small>
          </div>
        )}
      </For>
    </div>
  );
}

const WAVE = [
  8, 14, 22, 12, 26, 18, 9, 20, 28, 15, 10, 24, 17, 8, 21, 27, 13, 19, 9, 25,
  14, 22, 11, 18, 26, 12, 8, 20,
];
const PLAYED = 17;

export function CallFragment() {
  return (
    <div
      class="rx-window"
      role="img"
      aria-label="Запись звонка «Разбор правок» с расшифровкой по говорящим и готовым кратким содержанием."
    >
      <div class="rx-window-head">
        <span>Разбор правок</span>
        <span class="rx-dim">19:04 из 32:10</span>
      </div>
      <div class="rx-wave">
        <For each={WAVE}>
          {(height, index) => (
            <span
              data-played={index() < PLAYED}
              style={{ height: `${height}px` }}
            />
          )}
        </For>
      </div>
      <div class="rx-line">
        <small>Анна</small>
        Пункт 7 оставляем, срок сдвигаем на неделю.
      </div>
      <div class="rx-line">
        <small>Илья</small>
        Тогда я сегодня обновлю смету.
      </div>
      <div class="rx-line rx-line-ready">
        <SiteIcon name="doc" size={16} />
        Краткое содержание готово
      </div>
    </div>
  );
}

function Mention(props: { icon: SiteIconName; children: JSX.Element }) {
  return (
    <span class="rx-mention">
      <SiteIcon name={props.icon} size={14} />
      {props.children}
    </span>
  );
}

export function DocumentFragment() {
  return (
    <div
      class="rx-window rx-document"
      role="img"
      aria-label="Документ «Договор, версия 3»: в тексте упомянуты звонок и задача, правят его двое."
    >
      <div class="rx-document-title">Договор, версия 3</div>
      <div class="rx-document-people">
        <Avatar letter="А" />
        <Avatar letter="И" tone="green" />
        сейчас правят двое
      </div>
      <div class="rx-document-text">
        По итогам <Mention icon="call">Разбор правок</Mention> срок сдвигаем на
        неделю. Задача <Mention icon="task">Согласовать правки</Mention> открыта
        до пятницы.
      </div>
      <div class="rx-document-comment">
        <span class="rx-dim">Комментарий Анны</span>
        Пункт 7 проверим ещё раз перед отправкой.
      </div>
    </div>
  );
}

const LINKED = [
  { icon: 'mail', kind: 'Письмо', title: 'Правки к договору' },
  { icon: 'task', kind: 'Задача', title: 'Согласовать правки' },
  { icon: 'call', kind: 'Звонок', title: 'Разбор правок' },
  { icon: 'doc', kind: 'Документ', title: 'Договор, версия 3' },
] as const;

/** Four linked objects: a zigzag where it fits, one column where it does not. */
export function LinkedObjects() {
  return (
    <div
      class="rx-linked"
      role="img"
      aria-label="Письмо «Правки к договору» связано с задачей «Согласовать правки», задача со звонком «Разбор правок», звонок с документом «Договор, версия 3»."
    >
      <div class="rx-linked-board">
        <svg
          class="rx-linked-lines"
          width="656"
          height="436"
          viewBox="0 0 656 436"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          aria-hidden="true"
        >
          <path d="M290 77h100a24 24 0 0 1 24 24v26M366 161H190a24 24 0 0 0-24 24v50M290 269h100a24 24 0 0 1 24 24v26" />
        </svg>
        <For each={LINKED}>
          {(item) => (
            <div class="rx-linked-item" data-kind={item.icon}>
              <SiteIcon name={item.icon} size={22} />
              <span>
                <small>{item.kind}</small>
                {item.title}
              </span>
            </div>
          )}
        </For>
      </div>
    </div>
  );
}
