import { t } from '@app/lib/i18n';
import type { QuickActionTile, SectionQuickId } from './types';

export type SectionQuickMeta = {
  id: SectionQuickId;
  label: string;
  description: string;
};

export const SECTION_QUICK_ORDER: readonly SectionQuickId[] = [
  'tasks',
  'mail',
  'agents',
  'crm',
  'reviews',
  'passwords',
];

export const SECTION_QUICK_META: Record<SectionQuickId, SectionQuickMeta> = {
  tasks: {
    id: 'tasks',
    label: 'Задачи',
    description: 'Новая задача, сроки и доска статусов',
  },
  mail: {
    id: 'mail',
    label: 'Почта',
    description: 'Новое письмо, непрочитанные и избранные',
  },
  agents: {
    id: 'agents',
    label: 'Агенты',
    description: 'Новый агент, готовые инструкции и запуски',
  },
  crm: {
    id: 'crm',
    label: 'CRM',
    description: 'Воронка продаж',
  },
  reviews: {
    id: 'reviews',
    label: 'Ревью',
    description: 'Запросы на ревью и ваши запросы',
  },
  passwords: {
    id: 'passwords',
    label: 'Пароли',
    description: 'Новый логин и общие доступы',
  },
};

export const SECTION_QUICK_TILES: Record<SectionQuickId, QuickActionTile[]> = {
  tasks: [
    {
      id: 'tasks-create',
      title: 'Новая задача',
      description: 'Записать дело, срок и исполнителя',
      icon: 'plus-circle',
      tone: 'accent',
      actionKey: 'new-task',
    },
    {
      id: 'tasks-my-today',
      title: 'Мои на сегодня',
      description: 'Мои задачи со сроком сегодня',
      icon: 'list-checks',
      tone: 'success',
      actionKey: 'filter-today',
    },
    {
      id: 'tasks-overdue',
      title: 'Просроченные',
      description: 'Задачи списка, срок которых прошёл',
      icon: 'warning-circle',
      tone: 'failure',
      actionKey: 'filter-overdue',
    },
    {
      id: 'tasks-board',
      title: 'Доска статусов',
      description: 'Переключить на канбан-представление',
      icon: 'kanban',
      tone: 'neutral',
      actionKey: 'view-board',
    },
  ],
  mail: [
    {
      id: 'mail-compose',
      get title() {
        return t('mailView.quickCompose');
      },
      get description() {
        return t('mailView.quickComposeDescription');
      },
      icon: 'note-pencil',
      tone: 'accent',
      actionKey: 'compose',
    },
    {
      id: 'mail-unread',
      get title() {
        return t('mailView.quickUnread');
      },
      get description() {
        return t('mailView.quickUnreadDescription');
      },
      icon: 'list-checks',
      tone: 'success',
      actionKey: 'filter-unread',
    },
    {
      id: 'mail-favorites',
      get title() {
        return t('mailView.quickFavorites');
      },
      get description() {
        return t('mailView.quickFavoritesDescription');
      },
      icon: 'star',
      tone: 'neutral',
      actionKey: 'open-favorites',
    },
  ],
  agents: [
    {
      id: 'agents-new',
      title: 'Новый агент',
      description: 'Настроить ИИ-помощника под процесс',
      icon: 'robot',
      tone: 'accent',
      actionKey: 'new-agent',
    },
    {
      id: 'agents-prompts',
      title: 'Библиотека промптов',
      description: 'Готовые инструкции для агентов в разделе «Навыки»',
      icon: 'book-open',
      tone: 'warning',
      actionKey: 'open-prompts',
    },
    {
      id: 'agents-logs',
      title: 'Журнал запусков',
      description: 'Когда запускались автоматизации и чем всё закончилось',
      icon: 'pulse',
      tone: 'neutral',
      actionKey: 'open-logs',
    },
  ],
  crm: [
    {
      id: 'crm-pipeline',
      title: 'Воронка',
      description: 'Перейти к этапам и суммам сделок',
      icon: 'kanban',
      tone: 'success',
      actionKey: 'open-pipeline',
    },
  ],
  reviews: [
    {
      id: 'reviews-open-prs',
      title: 'Ожидают ревью',
      description: 'Запросы, где нужен ваш просмотр',
      icon: 'git-pull-request',
      tone: 'accent',
      actionKey: 'filter-pending',
    },
    {
      id: 'reviews-mine',
      title: 'Мои запросы',
      description: 'Отслеживать статусы проверок и правок',
      icon: 'git-branch',
      tone: 'success',
      actionKey: 'filter-mine',
    },
  ],
  passwords: [
    {
      id: 'passwords-new',
      title: 'Добавить доступ',
      description: 'Сохранить логин и пароль',
      icon: 'lock-key',
      tone: 'accent',
      actionKey: 'new-secret',
    },
    {
      id: 'passwords-shared',
      title: 'Общие доступы',
      description: 'Записи, открытые команде или выбранным людям',
      icon: 'users',
      tone: 'neutral',
      actionKey: 'filter-shared',
    },
  ],
};

export function getDefaultTileIds(sectionId: SectionQuickId): string[] {
  return SECTION_QUICK_TILES[sectionId]
    .filter((tile) => tile.defaultEnabled !== false)
    .map((tile) => tile.id);
}

export function getAllTilesForSection(
  sectionId: SectionQuickId
): QuickActionTile[] {
  return SECTION_QUICK_TILES[sectionId];
}
