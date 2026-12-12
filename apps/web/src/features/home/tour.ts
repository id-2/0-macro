import { VIEW_SHELL_TOUR } from '@app/components/view-shell/tour';
import { defineViewTour } from '@app/features/tours/core/view-tour';
import { interfaceLanguage } from '@app/lib/i18n';
import { defineTourTargets } from '@ui/components/Tour';

export const HOME_TOUR = defineTourTargets('home', ['list', 'filter']);

const tr = (ru: string, en: string) => (interfaceLanguage() === 'en' ? en : ru);

export const homeTour = defineViewTour({
  id: 'home',
  get title() {
    return tr('Главная', 'Home');
  },
  video: {
    youtubeId: 'Fn5hdzXsQQ8',
    get title() {
      return tr('Обзор Rox', 'Rox Product Demo');
    },
    duration: '4:45',
  },
  steps: [
    {
      target: HOME_TOUR.list,
      entry: VIEW_SHELL_TOUR.sidebarToggle,
      get entryLabel() {
        return tr(
          'Откройте список «Главная», чтобы продолжить',
          'Show your Home list to continue'
        );
      },
      get title() {
        return tr('Вся работа в одном месте', 'See your work together');
      },
      get description() {
        return tr(
          'На экране «Главная» собраны документы, личные сообщения, письма, задачи, файлы, агенты и групповые чаты.',
          'Home brings docs, DMs, emails, tasks, files, agents, and group chats into one place.'
        );
      },
    },
    {
      target: HOME_TOUR.filter,
      entry: VIEW_SHELL_TOUR.sidebarToggle,
      get entryLabel() {
        return tr(
          'Откройте список «Главная», чтобы продолжить',
          'Show your Home list to continue'
        );
      },
      get title() {
        return tr('Откройте контекст', 'Open the context');
      },
      get description() {
        return tr(
          'Выберите элемент, чтобы открыть предпросмотр рядом со списком. Используйте фильтр, чтобы сузить выдачу.',
          'Select an item to preview it beside your list. Use the filter to narrow what you see.'
        );
      },
    },
    {
      target: VIEW_SHELL_TOUR.main,
      get title() {
        return tr('Начните что-то новое', 'Start something new');
      },
      get description() {
        return tr(
          'Нажмите «Новый чат», чтобы поработать с агентом, или используйте «Создать» в боковой панели, чтобы создать документ, задачу или чат.',
          'Choose New to work with an agent, or use Create in the sidebar to start a document, task, or conversation.'
        );
      },
    },
  ],
});
