import homeTutorialVideo from '@app/features/video-tutorials/assets/home.mp4';
import { createSignal, For, Show } from 'solid-js';

export type ShortcutCheatItem = {
  keys: string[];
  label: string;
};

export const SHORTCUT_ITEMS: ShortcutCheatItem[] = [
  { keys: ['⌘', 'K'], label: 'Палитра команд' },
  { keys: ['⌘', 'J'], label: 'Спросить Rox' },
  { keys: ['⌘', '1'], label: 'Главная' },
  { keys: ['⌘', '2'], label: 'Диск и базы' },
  { keys: ['⌘', '3'], label: 'Чаты команды' },
  { keys: ['⌘', '↵'], label: 'Отправить запрос' },
  { keys: ['G', 'T'], label: 'Мои задачи' },
  { keys: ['?'], label: 'Все шорткаты' },
];

export type ShortcutsWidgetProps = {
  onRunShortcut?: (item: ShortcutCheatItem) => void;
};

export function ShortcutsWidget(props: ShortcutsWidgetProps) {
  return (
    <section
      data-testid="shortcuts-widget"
      class="flex h-full flex-col rounded-xl border border-edge-muted/70 bg-surface p-3"
    >
      <div class="mb-2 flex items-center justify-between">
        <h2 class="text-[12px] font-semibold tracking-tight text-ink">
          Шорткаты
        </h2>
        <span class="text-[10px] text-ink-extra-muted">Cheat Sheet</span>
      </div>
      <div class="grid grid-cols-2 gap-x-3 gap-y-1.5">
        <For each={SHORTCUT_ITEMS}>
          {(item) => (
            <button
              type="button"
              onClick={() => props.onRunShortcut?.(item)}
              class="flex items-center justify-between gap-1.5 rounded-md px-1 py-0.5 text-left transition-colors hover:bg-hover/50 focus-visible:outline-2 focus-visible:outline-accent"
            >
              <span class="truncate text-[10px] text-ink-muted">
                {item.label}
              </span>
              <span class="flex shrink-0 items-center gap-0.5">
                <For each={item.keys}>
                  {(k) => (
                    <kbd class="inline-flex min-w-[16px] items-center justify-center rounded border border-edge-muted bg-hover/60 px-1 py-px font-mono text-[9px] font-medium text-ink">
                      {k}
                    </kbd>
                  )}
                </For>
              </span>
            </button>
          )}
        </For>
      </div>
    </section>
  );
}

export type VideoLessonMeta = {
  id: string;
  title: string;
  duration: string;
  category: string;
  gradientClass: string;
  lessonSlug: string;
};

/** Metadata linked to the workspace video tutorials & onboarding lessons. */
export const VIDEO_LESSONS: VideoLessonMeta[] = [
  {
    id: 'vid-command-k',
    title: 'Командная палитра и быстрый поиск',
    duration: '1:45',
    category: 'Основы',
    gradientClass: 'from-sky-500/25 via-indigo-500/20 to-slate-900/20',
    lessonSlug: 'command-k',
  },
  {
    id: 'vid-mentions',
    title: 'Контекстные @-упоминания и базы',
    duration: '2:30',
    category: 'Rox AI',
    gradientClass: 'from-violet-500/25 via-fuchsia-500/20 to-slate-900/20',
    lessonSlug: 'markdown-mentions',
  },
  {
    id: 'vid-sidebar',
    title: 'Настройка Bento и боковой панели',
    duration: '2:10',
    category: 'Навигация',
    gradientClass: 'from-emerald-500/25 via-teal-500/20 to-slate-900/20',
    lessonSlug: 'sidebar-nav',
  },
];

export type VideoLessonsWidgetProps = {
  lessons?: VideoLessonMeta[];
  onOpenLesson?: (lesson: VideoLessonMeta) => void;
};

export function VideoLessonsWidget(props: VideoLessonsWidgetProps) {
  const lessons = () => props.lessons ?? VIDEO_LESSONS;
  const [previewLesson, setPreviewLesson] =
    createSignal<VideoLessonMeta | null>(null);

  const handleOpen = (lesson: VideoLessonMeta) => {
    if (props.onOpenLesson) {
      props.onOpenLesson(lesson);
      return;
    }
    setPreviewLesson(lesson);
  };

  return (
    <section
      data-testid="video-lessons-widget"
      class="flex h-full flex-col rounded-xl border border-edge-muted/70 bg-surface p-3"
    >
      <div class="mb-2 flex items-center justify-between">
        <h2 class="text-[12px] font-semibold tracking-tight text-ink">
          Видеоуроки
        </h2>
        <span class="text-[10px] tabular-nums text-ink-extra-muted">
          {lessons().length} ролика
        </span>
      </div>

      <div class="flex flex-col gap-2">
        <For each={lessons()}>
          {(lesson) => (
            <button
              type="button"
              onClick={() => handleOpen(lesson)}
              class="group flex items-center gap-2.5 rounded-lg p-1 text-left transition-colors hover:bg-hover/60"
            >
              <div
                class={`relative flex aspect-video w-[72px] shrink-0 items-center justify-center overflow-hidden rounded-md border border-edge-muted/60 bg-gradient-to-br ${lesson.gradientClass}`}
              >
                <span class="flex size-5 items-center justify-center rounded-full bg-surface/90 text-ink shadow-xs">
                  <svg viewBox="0 0 12 12" class="size-2.5 fill-current pl-0.5">
                    <path d="M3 2.2 9.5 6 3 9.8V2.2Z" />
                  </svg>
                </span>
                <span class="absolute right-1 bottom-0.5 rounded bg-ink/75 px-1 text-[8px] font-medium tabular-nums text-surface">
                  {lesson.duration}
                </span>
              </div>
              <div class="min-w-0 flex-1">
                <div class="truncate text-[11px] font-medium text-ink">
                  {lesson.title}
                </div>
                <div class="text-[10px] text-ink-extra-muted">
                  {lesson.category}
                </div>
              </div>
            </button>
          )}
        </For>
      </div>

      <Show when={previewLesson()}>
        {(lesson) => (
          <div
            role="dialog"
            aria-modal="true"
            aria-label={lesson().title}
            data-testid="video-lesson-modal"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4"
            onClick={() => setPreviewLesson(null)}
          >
            <div
              class="w-full max-w-2xl overflow-hidden rounded-2xl border border-edge-muted bg-surface shadow-2xl"
              onClick={(e) => e.stopPropagation()}
            >
              <div class="flex items-center justify-between gap-3 border-b border-edge-muted px-4 py-3">
                <div class="min-w-0">
                  <div class="truncate text-sm font-semibold text-ink">
                    {lesson().title}
                  </div>
                  <div class="text-xs text-ink-muted">
                    {lesson().category} · {lesson().duration}
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() => setPreviewLesson(null)}
                  class="rounded-lg border border-edge-muted px-2.5 py-1 text-xs font-medium text-ink transition-colors hover:bg-hover"
                >
                  Закрыть
                </button>
              </div>
              <div class="bg-black">
                <video
                  src={homeTutorialVideo}
                  controls
                  playsinline
                  class="aspect-video w-full"
                />
              </div>
            </div>
          </div>
        )}
      </Show>
    </section>
  );
}

export type TeamAnnouncement = {
  id: string;
  title: string;
  description: string;
  dateLabel: string;
  startIso: string;
  endIso: string;
  live?: boolean;
  location?: string;
};

export const TEAM_ANNOUNCEMENTS: TeamAnnouncement[] = [
  {
    id: 'ann-bento-live',
    title: 'Демо Home Bento v4 и Rox R1 Max',
    description:
      'Живой разбор новых виджетов, док-панелей и сценариев автоматизации.',
    dateLabel: 'Сегодня, 18:00',
    startIso: '2026-12-21T15:00:00.000Z',
    endIso: '2026-12-21T16:00:00.000Z',
    live: true,
    location: 'Rox Meet',
  },
  {
    id: 'ann-office-hours',
    title: 'Q&A с командой продукта',
    description: 'Обсуждаем роадмап на Q1 и отвечаем на вопросы пользователей.',
    dateLabel: 'Чт, 17:00',
    startIso: '2026-12-24T14:00:00.000Z',
    endIso: '2026-12-24T14:45:00.000Z',
    location: 'Rox Meet',
  },
];

function formatIcsUtc(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return '20261221T150000Z';
  return date
    .toISOString()
    .replace(/[-:]/g, '')
    .replace(/\.\d{3}Z$/, 'Z');
}

function escapeIcsText(value: string): string {
  return value
    .replace(/\\/g, '\\\\')
    .replace(/\n/g, '\\n')
    .replace(/,/g, '\\,')
    .replace(/;/g, '\\;');
}

/** Build an RFC 5545 .ics calendar string for a Rox team announcement. */
export function buildAnnouncementIcs(announcement: TeamAnnouncement): string {
  const lines = [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//Rox//Home Bento//RU',
    'CALSCALE:GREGORIAN',
    'BEGIN:VEVENT',
    `UID:${escapeIcsText(announcement.id)}@rox.one`,
    `DTSTAMP:${formatIcsUtc(new Date().toISOString())}`,
    `DTSTART:${formatIcsUtc(announcement.startIso)}`,
    `DTEND:${formatIcsUtc(announcement.endIso)}`,
    `SUMMARY:${escapeIcsText(announcement.title)}`,
    `DESCRIPTION:${escapeIcsText(announcement.description)}`,
  ];
  if (announcement.location) {
    lines.push(`LOCATION:${escapeIcsText(announcement.location)}`);
  }
  lines.push('END:VEVENT', 'END:VCALENDAR');
  return lines.join('\r\n');
}

export function downloadAnnouncementIcs(announcement: TeamAnnouncement): void {
  const ics = buildAnnouncementIcs(announcement);
  if (typeof Blob === 'undefined' || typeof URL === 'undefined') return;
  const blob = new Blob([ics], { type: 'text/calendar;charset=utf-8' });
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = `${announcement.id}.ics`;
  document.body.appendChild(link);
  link.click();
  link.remove();
  URL.revokeObjectURL(url);
}

export type TeamAnnouncementsWidgetProps = {
  announcements?: TeamAnnouncement[];
  onAddToCalendar?: (announcement: TeamAnnouncement) => void;
};

export function TeamAnnouncementsWidget(props: TeamAnnouncementsWidgetProps) {
  const items = () => props.announcements ?? TEAM_ANNOUNCEMENTS;

  const handleAdd = (announcement: TeamAnnouncement) => {
    if (props.onAddToCalendar) {
      props.onAddToCalendar(announcement);
    } else {
      downloadAnnouncementIcs(announcement);
    }
  };

  return (
    <section
      data-testid="team-announcements-widget"
      class="flex h-full flex-col rounded-xl border border-edge-muted/70 bg-surface p-3"
    >
      <div class="mb-2 flex items-center justify-between gap-2">
        <h2 class="text-[12px] font-semibold tracking-tight text-ink">
          Анонсы · от команды Rox
        </h2>
      </div>

      <div class="flex flex-col gap-2">
        <For each={items()}>
          {(item) => (
            <div class="flex flex-col gap-1 rounded-lg border border-edge-muted/50 bg-hover/25 p-2">
              <div class="flex items-center justify-between gap-2">
                <div class="flex min-w-0 items-center gap-1.5">
                  <Show when={item.live}>
                    <span class="inline-flex shrink-0 items-center gap-1 rounded-full bg-rose-500/15 px-1.5 py-px text-[9px] font-semibold uppercase tracking-wide text-rose-600 dark:text-rose-400">
                      <span class="size-1.5 rounded-full bg-rose-500" />
                      Live
                    </span>
                  </Show>
                  <span class="truncate text-[11px] font-medium text-ink">
                    {item.title}
                  </span>
                </div>
              </div>
              <p class="line-clamp-2 text-[10px] leading-snug text-ink-muted">
                {item.description}
              </p>
              <div class="mt-0.5 flex items-center justify-between gap-2">
                <span class="text-[10px] tabular-nums text-ink-extra-muted">
                  {item.dateLabel}
                </span>
                <button
                  type="button"
                  onClick={() => handleAdd(item)}
                  class="rounded-md border border-edge-muted bg-surface px-1.5 py-0.5 text-[10px] font-medium text-ink transition-colors hover:bg-hover"
                >
                  В календарь
                </button>
              </div>
            </div>
          )}
        </For>
      </div>
    </section>
  );
}
