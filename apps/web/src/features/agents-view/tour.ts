import { VIEW_SHELL_TOUR } from '@app/components/view-shell/tour';
import { APP_TOUR } from '@app/features/command/sidebar/tour';
import { defineViewTour } from '@app/features/tours/core/view-tour';
import { interfaceLanguage } from '@app/lib/i18n';
import { defineTourTargets } from '@ui/components/Tour';

export const AGENTS_TOUR = defineTourTargets('agents', [
  'modeSwitch',
  'rosterNav',
  'picker',
  'composer',
  'agentList',
  'agentSetup',
]);

const tr = (ru: string, en: string) => (interfaceLanguage() === 'en' ? en : ru);

const openRoster = {
  entry: [AGENTS_TOUR.rosterNav, VIEW_SHELL_TOUR.sidebarToggle],
  get entryLabel() {
    return tr(
      'Откройте раздел «Агенты», чтобы продолжить',
      'Open Agents to continue'
    );
  },
};

export const agentsTour = defineViewTour({
  id: 'agents',
  get title() {
    return tr('Агенты', 'Agents');
  },
  steps: [
    {
      target: AGENTS_TOUR.modeSwitch,
      entry: APP_TOUR.createMenu,
      get entryLabel() {
        return tr(
          'Выберите «Создать → Агент», чтобы начать диалог',
          'Choose Create → Agent to start a conversation'
        );
      },
      get title() {
        return tr('Выберите Авто, Чат или Код', 'Choose Auto, Chat, or Code');
      },
      get description() {
        return tr(
          '«Авто» отправляет запрос вашему обычному чат-агенту или агенту для кода, если задача связана с разработкой. «Чат» запускает агента для работы с документами и сервисами. «Код» запускает агента разработки в репозитории. Фильтруйте боковую панель, чтобы находить нужные диалоги.',
          'Auto sends each prompt to your usual chat agent, or to your usual coding agent when it needs code work. Chat starts an agent that works with your documents and apps. Code starts a coding agent on a repository. Filter the sidebar to find either kind.'
        );
      },
    },
    {
      target: AGENTS_TOUR.picker,
      // Auto has no picker; choosing Chat or Code shows it.
      entry: [AGENTS_TOUR.modeSwitch, APP_TOUR.createMenu],
      get entryLabel() {
        return tr(
          'Выберите «Чат» или «Код», чтобы указать агента',
          'Choose Chat or Code to pick an agent'
        );
      },
      get title() {
        return tr('Выберите агента и модель', 'Choose your agent and model');
      },
      get description() {
        return tr(
          'Откройте этот список, чтобы выбрать агента для текущего режима. В режиме «Чат» здесь также доступны модели Rox; в подменю каждого агента можно выбрать модель для конкретного диалога.',
          'Open this picker to choose an agent for the current mode. In Chat, Rox’s models are listed here too; each agent’s submenu lets you choose a model for that conversation.'
        );
      },
    },
    {
      target: AGENTS_TOUR.agentList,
      ...openRoster,
      get title() {
        return tr(
          'Чат-агенты работают с вашим контекстом',
          'Chat agents work with your context'
        );
      },
      get description() {
        return tr(
          'Чат-агенты используют инструкции и подключённые инструменты для поиска, написания текстов и работы с документами и переписками. Здесь находятся агенты вашей команды и ваши личные агенты.',
          'Chat agents use instructions and connected tools to research, write, and work with your documents and conversations. Your team and private agents live here.'
        );
      },
    },
    {
      target: AGENTS_TOUR.agentSetup,
      ...openRoster,
      get title() {
        return tr(
          'Агенты для кода работают с репозиториями',
          'Coding agents work on code'
        );
      },
      get description() {
        return tr(
          'Агенты для кода работают в Cursor или на устройстве, подключённом через macrod. Подключите их здесь, а при создании агента выберите, где он будет запускаться.',
          'Coding agents run in Cursor or on a machine you pair with macrod. Connect them here, then choose where each agent runs when you create it.'
        );
      },
    },
    {
      target: AGENTS_TOUR.agentList,
      ...openRoster,
      get title() {
        return tr(
          'Делитесь агентами с командой',
          'Share agents with your team'
        );
      },
      get description() {
        return tr(
          'Командные агенты доступны коллегам; личные принадлежат только вам. При создании или редактировании агента выберите «Команда» или «Личный» вместе с инструкциями и инструментами.',
          'Team agents are available to teammates; private agents belong to you. When creating or editing an agent, choose Team or Private alongside its instructions and tools.'
        );
      },
    },
    {
      target: APP_TOUR.createMenu,
      get title() {
        return tr(
          'Поставьте повторяющиеся задачи на расписание',
          'Put recurring work on a schedule'
        );
      },
      get description() {
        return tr(
          'Используйте «Создать → Рутина», чтобы задать агенту инструкции и расписание — например, еженедельную сводку или ежедневный разбор. Просматривайте запуски рутины и ставьте её на паузу при необходимости.',
          'Use Create → Routine to give an agent instructions and a schedule—for example, a weekly summary or daily triage. Review the routine’s runs and pause it when you need to.'
        );
      },
    },
  ],
});
