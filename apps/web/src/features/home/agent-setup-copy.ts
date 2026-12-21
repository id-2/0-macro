import { interfaceLanguage } from '@app/lib/i18n';
import type { SetupCapability, SetupClient } from './agent-setup';

const ru = {
  title: 'Настройте Rox с вашим ИИ',
  connect: 'Подключите приложение',
  prompt: 'Отправьте запрос',
  progress: 'Следите за настройкой',
  manual: 'Подключить интеграции вручную',
  choose: 'Выберите приложение, в котором работаете',
  other: 'Другой MCP-клиент',
  local: 'С доступом к файлам',
  cloud: 'Без доступа к файлам',
  files: 'Может ли приложение читать файлы на этом устройстве?',
  waiting:
    'Ожидаем разрешение на подключение. Подтвердите его в выбранном приложении; окно обновится само.',
  noUrl:
    'В этом окружении адрес для подключения ИИ не настроен. Вы можете подключить интеграции вручную.',
  address: 'Адрес Rox',
  copyAddress: 'Скопировать адрес',
  copyPrompt: 'Скопировать запрос',
  copied: 'Скопировано',
  copyFailed: 'Не удалось скопировать. Выделите и скопируйте текст вручную.',
  promptHelp:
    'Вставьте запрос в чат подключённого приложения. Можно описать задачу своими словами или выбрать /rox-setup, если приложение показывает команды Rox.',
  promptText:
    'Настрой моё пространство в Rox инструментами онбординга Rox.\nПредложи, что перенести и подключить; не переноси пароли, ключи и другие секреты, а спорные данные сначала покажи мне.',
  waitingAgent: 'Ожидаем, пока ваш ИИ начнёт настройку.',
  inProgress: 'В работе',
  done: 'Шаг закрыт',
  pending: 'Ожидает',
  memory: 'Память и предпочтения',
  history: 'История чатов',
  connections: 'Подключения',
  workspace: 'Рабочее пространство',
  items: 'Что добавлено',
  emptyItems: 'Этот сеанс ещё ничего не добавил.',
  noProviders: 'ИИ пока не запросил подключение сервисов.',
  connected: 'Подключено',
  connectService: 'Подключить',
  loading: 'Получаем состояние настройки…',
  readFailed:
    'Не удалось обновить состояние. Показаны последние полученные данные, если они есть.',
  writeFailed:
    'Не удалось выполнить действие. Проверьте соединение и повторите попытку.',
  tooMany: 'Слишком много запросов. Повторите чуть позже.',
  retry: 'Повторить',
  expired:
    'Сеанс остановлен после 24 часов бездействия. Можно продолжить с того же шага.',
  renew: 'Продолжить настройку',
  complete: 'Настройка завершена',
  rolledBack: 'Импорт отменён',
  preserved: 'Сохранено изменённых записей',
  undo: 'Откатить импорт',
  undoTitle: 'Откатить этот импорт?',
  undoBody:
    'Rox удалит только неизменённые записи, добавленные этим сеансом. Ваши правки, записи вне сеанса и подключённые аккаунты останутся.',
  undoFailed:
    'Не удалось завершить откат. Обновите состояние или повторите откат.',
  uploadTitle: 'Добавить историю чатов',
  uploadHelp:
    'Необязательно. Выберите стандартный экспорт ChatGPT или Claude: ZIP или JSON до 32 МБ.',
  uploadButton: 'Загрузить',
  uploadFile: 'Файл экспорта',
  uploadRejected: 'Выберите непустой ZIP или JSON размером не более 32 МБ.',
  uploading: 'Отправляем файл…',
  uploadQueued: 'Архив в очереди',
  uploadProcessing: 'Rox обрабатывает архив',
  uploadComplete: 'Архив обработан',
  uploadFailed:
    'Не удалось импортировать архив. Проверьте формат и повторите попытку.',
  uploadProgressFailed:
    'Не удалось получить состояние импорта. Повторяем запрос.',
  imported: 'Добавлено диалогов',
  duplicates: 'Пропущено дубликатов',
  processed: 'Обработано диалогов',
} as const;

const en: Record<keyof typeof ru, string> = {
  title: 'Set up Rox with your AI',
  connect: 'Connect your app',
  prompt: 'Send the prompt',
  progress: 'Follow setup',
  manual: 'Set up integrations manually',
  choose: 'Choose the app you work in',
  other: 'Other MCP client',
  local: 'Can read local files',
  cloud: 'Cannot read local files',
  files: 'Can this app read files on this device?',
  waiting:
    'Waiting for authorization. Approve the connection in your app; this window will update automatically.',
  noUrl:
    'This environment has no AI connection address. You can still set up integrations manually.',
  address: 'Rox server address',
  copyAddress: 'Copy address',
  copyPrompt: 'Copy prompt',
  copied: 'Copied',
  copyFailed: 'Could not copy. Select the text and copy it manually.',
  promptHelp:
    'Paste this prompt into your connected app. You can also ask in your own words or select /rox-setup if your app lists Rox commands.',
  promptText:
    'Set up my workspace using the Rox onboarding tools.\nSuggest what to import and connect; skip passwords, keys and other secrets, and show me any questionable data first.',
  waitingAgent: 'Waiting for your AI to start setup.',
  inProgress: 'In progress',
  done: 'Step finished',
  pending: 'Waiting',
  memory: 'Memory and preferences',
  history: 'Chat history',
  connections: 'Connections',
  workspace: 'Workspace',
  items: 'Items added',
  emptyItems: 'This run has not added any items yet.',
  noProviders: 'Your AI has not requested any service connections yet.',
  connected: 'Connected',
  connectService: 'Connect',
  loading: 'Getting setup status…',
  readFailed:
    'Could not refresh setup. The last available status is shown, if any.',
  writeFailed:
    'Could not complete the action. Check your connection and try again.',
  tooMany: 'Too many requests. Try again shortly.',
  retry: 'Try again',
  expired:
    'This run paused after 24 hours of inactivity. You can pick up where you left off.',
  renew: 'Resume setup',
  complete: 'Setup complete',
  rolledBack: 'Import undone',
  preserved: 'Edited items kept',
  undo: 'Undo import',
  undoTitle: 'Undo this import?',
  undoBody:
    'Rox will remove only unchanged items added by this run. Your edits, items from outside this run and connected accounts will remain.',
  undoFailed:
    'Could not finish undoing the import. Refresh the status or try undoing it again.',
  uploadTitle: 'Add chat history',
  uploadHelp:
    'Optional. Choose a standard ChatGPT or Claude export: ZIP or JSON up to 32 MB.',
  uploadButton: 'Upload',
  uploadFile: 'Export file',
  uploadRejected: 'Choose a non-empty ZIP or JSON file no larger than 32 MB.',
  uploading: 'Sending the file…',
  uploadQueued: 'Archive queued',
  uploadProcessing: 'Rox is processing the archive',
  uploadComplete: 'Archive processed',
  uploadFailed: 'Could not import the archive. Check the format and try again.',
  uploadProgressFailed: 'Could not get import status. Retrying.',
  imported: 'Chats added',
  duplicates: 'Duplicates skipped',
  processed: 'Chats processed',
};

export const setupCopy = () => (interfaceLanguage() === 'en' ? en : ru);

export const setupClients = [
  { id: 'claude', label: 'Claude', capability: 'cloud' },
  { id: 'chatgpt', label: 'ChatGPT', capability: 'cloud' },
  { id: 'cursor', label: 'Cursor', capability: 'local' },
  { id: 'cli', label: 'Claude Code / Codex CLI', capability: 'local' },
  { id: 'other', capability: 'cloud' },
] as const satisfies readonly {
  id: SetupClient;
  label?: string;
  capability: SetupCapability;
}[];

export function setupInstructions(client: SetupClient) {
  const english = interfaceLanguage() === 'en';
  switch (client) {
    case 'claude':
      return english
        ? 'In Claude on the web, open Settings → Connectors → Add custom connector. Name it Rox, paste the address below and approve the connection.'
        : 'В веб-версии Claude откройте «Настройки → Подключения → Добавить своё подключение». Назовите его Rox, вставьте адрес ниже и подтвердите доступ.';
    case 'chatgpt':
      return english
        ? 'In ChatGPT, open Settings → Apps → Advanced settings and turn on Developer mode. Create an app called Rox with the address below, then sign in. Your plan or workspace administrator may limit this feature.'
        : 'В ChatGPT откройте «Настройки → Приложения → Расширенные настройки» и включите режим разработчика. Создайте приложение Rox с адресом ниже и войдите в аккаунт. Функция зависит от тарифа и настроек рабочей группы.';
    case 'cursor':
      return english
        ? 'In Cursor, open Settings → Tools & MCP → New MCP Server. Add the configuration below for Rox, then choose Connect and sign in.'
        : 'В Cursor откройте «Настройки → Tools & MCP → New MCP Server». Добавьте настройку Rox из примера ниже, затем нажмите Connect и войдите в аккаунт.';
    case 'cli':
      return english
        ? 'Run the command for your terminal app, then approve Rox in the browser. In Claude Code, open /mcp to sign in if prompted.'
        : 'Выполните команду для своего приложения в терминале и разрешите доступ в браузере. Если Claude Code попросит войти, откройте /mcp.';
    case 'other':
      return english
        ? 'Find the option to add an MCP server to your app. Choose Streamable HTTP and OAuth if asked, paste the address and sign in to Rox.'
        : 'Найдите в приложении добавление сервера MCP. Если появится выбор, укажите Streamable HTTP и OAuth. Вставьте адрес ниже и войдите в Rox.';
  }
}

export function setupItemLabel(kind: string) {
  const english = interfaceLanguage() === 'en';
  switch (kind) {
    case 'memory':
      return english ? 'Memory entries' : 'Записи памяти';
    case 'archive':
      return english ? 'Archived chats' : 'Архивные диалоги';
    case 'overview':
      return english ? 'Workspace overview' : 'Обзор пространства';
    case 'task':
      return english ? 'Tasks' : 'Задачи';
    case 'table':
      return english ? 'Tables' : 'Таблицы';
    case 'view':
      return english ? 'Saved views' : 'Сохранённые представления';
    default:
      return kind;
  }
}
