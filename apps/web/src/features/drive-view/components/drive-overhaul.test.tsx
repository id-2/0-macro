import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  DATABASE_TEMPLATES,
  DatabaseTemplatesStrip,
  PINNED_BASES_STORAGE_KEY,
} from '../../database/components/DatabaseTemplatesStrip';
import {
  DocumentTagBadges,
  DRIVE_DOC_TAGS_STORAGE_KEY,
} from './DocumentTagBadges';
import { DrivePinnedFoldersBar } from './DrivePinnedFoldersBar';
import { DriveQuickActionsBar } from './DriveQuickActionsBar';

beforeEach(() => {
  localStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe('DriveQuickActionsBar', () => {
  it('renders 4 quick action tiles and invokes callbacks', () => {
    const onCreate = vi.fn();
    const onUpload = vi.fn();
    const onNewBase = vi.fn();
    const onTemplates = vi.fn();

    render(() => (
      <DriveQuickActionsBar
        onCreate={onCreate}
        onUpload={onUpload}
        onNewBase={onNewBase}
        onTemplates={onTemplates}
      />
    ));

    fireEvent.click(screen.getByRole('button', { name: /Создать/i }));
    fireEvent.click(screen.getByRole('button', { name: /Загрузить/i }));
    fireEvent.click(screen.getByRole('button', { name: /Новая база/i }));
    fireEvent.click(screen.getByRole('button', { name: /Шаблоны/i }));

    expect(onCreate).toHaveBeenCalledTimes(1);
    expect(onUpload).toHaveBeenCalledTimes(1);
    expect(onNewBase).toHaveBeenCalledTimes(1);
    expect(onTemplates).toHaveBeenCalledTimes(1);
  });
});

describe('DrivePinnedFoldersBar', () => {
  const folders = [
    { id: 'f1', name: 'Дизайн' },
    { id: 'f2', name: 'Продукт' },
    { id: 'f3', name: 'Финансы' },
  ];

  it('pins, opens, and unpins folders', () => {
    const onSelectFolder = vi.fn();
    const [pinnedIds, setPinnedIds] = createSignal<string[]>([]);
    const togglePin = (id: string) =>
      setPinnedIds((ids) =>
        ids.includes(id) ? ids.filter((item) => item !== id) : [...ids, id]
      );
    render(() => (
      <DrivePinnedFoldersBar
        folders={folders}
        fileCounts={{ f1: 12, f2: 4 }}
        pinnedIds={pinnedIds()}
        onTogglePin={togglePin}
        onSelectFolder={onSelectFolder}
      />
    ));

    fireEvent.click(screen.getByRole('button', { name: 'Закрепить' }));
    fireEvent.click(screen.getByRole('button', { name: 'Дизайн' }));

    expect(pinnedIds()).toEqual(['f1']);
    expect(screen.getByLabelText('12 файлов')).toBeTruthy();

    const pinnedButton = screen
      .getByTestId('drive-pinned-folders-grid')
      .querySelector('button');
    expect(pinnedButton).not.toBeNull();
    if (pinnedButton) fireEvent.click(pinnedButton);
    expect(onSelectFolder).toHaveBeenCalledWith('f1');

    fireEvent.click(
      screen.getByRole('button', { name: 'Открепить папку Дизайн' })
    );
    expect(pinnedIds()).toEqual([]);
  });
});

describe('DocumentTagBadges', () => {
  it('toggles preset tags, creates custom colored tags, and persists state', () => {
    render(() => <DocumentTagBadges entityId="doc-42" />);

    fireEvent.click(screen.getByRole('button', { name: 'Выбрать теги' }));
    fireEvent.click(screen.getByRole('button', { name: 'Важно' }));

    const input = screen.getByLabelText('Название нового тега');
    fireEvent.input(input, { target: { value: 'Релиз Q4' } });
    fireEvent.click(screen.getByLabelText('Цвет: Зелёный'));
    fireEvent.click(screen.getByRole('button', { name: 'Добавить' }));

    const stored = JSON.parse(
      localStorage.getItem(DRIVE_DOC_TAGS_STORAGE_KEY) ?? '{}'
    );
    expect(stored.byEntity['doc-42']).toContain('important');
    expect(
      stored.catalog.some((tag: { label: string }) => tag.label === 'Релиз Q4')
    ).toBe(true);

    fireEvent.click(screen.getByRole('button', { name: 'Убрать тег Важно' }));
    const afterRemove = JSON.parse(
      localStorage.getItem(DRIVE_DOC_TAGS_STORAGE_KEY) ?? '{}'
    );
    expect(afterRemove.byEntity['doc-42']).not.toContain('important');
  });
});

describe('DatabaseTemplatesStrip', () => {
  it('renders 4 template cards and fires onSelectTemplate', () => {
    const onSelectTemplate = vi.fn();
    render(() => (
      <DatabaseTemplatesStrip onSelectTemplate={onSelectTemplate} />
    ));

    expect(DATABASE_TEMPLATES).toHaveLength(4);
    for (const label of [
      'Продажи и CRM',
      'Роудмап и OKR',
      'Найм',
      'Контент-план',
    ]) {
      expect(screen.getByText(label)).toBeTruthy();
    }

    fireEvent.click(screen.getByRole('button', { name: /Продажи и CRM/i }));
    expect(onSelectTemplate).toHaveBeenCalledWith(
      expect.objectContaining({ id: 'sales-crm' })
    );
  });

  it('renders pinned bases and allows unpinning', () => {
    localStorage.setItem(PINNED_BASES_STORAGE_KEY, JSON.stringify(['b1']));
    const onOpenBase = vi.fn();

    render(() => (
      <DatabaseTemplatesStrip
        bases={[
          { id: 'b1', name: 'Клиенты', recordCount: 24 },
          { id: 'b2', name: 'Задачи', recordCount: 9 },
        ]}
        onOpenBase={onOpenBase}
      />
    ));

    fireEvent.click(screen.getByRole('button', { name: /^Клиенты/i }));
    expect(onOpenBase).toHaveBeenCalledWith('b1');

    fireEvent.click(
      screen.getByRole('button', { name: 'Открепить базу Клиенты' })
    );
    const after = JSON.parse(
      localStorage.getItem(PINNED_BASES_STORAGE_KEY) ?? '[]'
    );
    expect(after).toEqual([]);
  });
});
