export default {
  title: 'Компьютеры',
  description: 'Провайдеры и компьютеры, на которых работают ваши агенты.',
  backToAgents: 'Агенты',
  newMachine: 'Новый компьютер',
  builtInMachines: 'Встроенные среды',
  builtIn: 'Встроено',
  roxDescription:
    'Собственный агент Rox, быстрый и мощный. Работает через официальные инструменты Rox и MCP.',
  connected: 'Подключено',
  offline: 'Не в сети',
  rename: 'Переименовать',
  remove: 'Удалить',
  machinesLoadFailed: 'Не удалось загрузить компьютеры. Обновите страницу.',
  lastConnected: 'Последнее подключение: {{date}}',
  neverConnected: 'Ещё не подключался',
  removeFailed: 'Не удалось удалить компьютер',
  renameFailed: 'Не удалось переименовать компьютер',
  renameTitle: 'Переименование компьютера',
  name: 'Название',
  cancel: 'Отмена',
  save: 'Сохранить',
  saving: 'Сохраняем…',
  removeTitle: 'Удалить «{{name}}»?',
  removeDescription:
    'Агенты на этом компьютере остановятся, пока он не будет подключён снова. Программу roxd на нём придётся привязать заново.',
  removeMachine: 'Удалить компьютер',
  removing: 'Удаляем…',
  cursorDescription:
    'Подключите к Rox свою подписку Cursor и управляйте сессиями Cursor Cloud прямо в приложении.',
  cursorConnected: 'Cursor подключён',
  cursorSaveFailed: 'Не удалось сохранить API-ключ Cursor',
  cursorDisconnectFailed: 'Не удалось отключить Cursor',
  cursorKeyFormat: 'API-ключи Cursor начинаются с {{prefixes}}',
  cursorDisconnectTitle: 'Отключить Cursor?',
  cursorDisconnectBody:
    'Rox удалит свою копию API-ключа, но в самом Cursor ключ останется действующим. Отозвать его можно в кабинете Cursor.',
  disconnect: 'Отключить',
  cursorLoading: 'Загружаем подключение Cursor',
  cursorLoadFailed:
    'Не удалось загрузить подключение Cursor. Обновите страницу.',
  apiKey: 'API-ключ',
  cursorKeyHelp:
    'Создайте API-ключ в Cursor и вставьте его сюда. Rox хранит ключ в зашифрованном виде.',
  defaultModel: 'Модель по умолчанию',
  cursorModelHelp:
    'С этой модели начинаются новые сессии `@cursor`. Рекомендуемые модели показаны сверху, остальные — в пункте «Другие модели».',
  cursorDisconnectHelp:
    'При отключении Rox удалит свою копию ключа, но в Cursor он останется действующим.',
  connectCursor: 'Подключить Cursor',
  connecting: 'Подключаем…',
  connectCursorDescription:
    'Запускайте агентов по своей подписке Cursor. Сессии идут в Cursor Cloud, а ход работы виден в Rox.',
  back: 'Назад',
  cursorSteps: 'Шаги подключения Cursor',
  cursorCreateKey: 'Создайте API-ключ в Cursor',
  cursorCreateKeyHelp:
    'В кабинете Cursor откройте раздел «API & SSH Keys» и нажмите «New API Key».',
  cursorKeysImage:
    'Кабинет Cursor: открыт раздел API & SSH Keys, видна кнопка New API Key',
  cursorOpenKeys: 'Открыть API & SSH Keys',
  cursorPasteKey: 'Вставьте API-ключ',
  cursorKeyUse:
    'Rox хранит ключ в зашифрованном виде и использует только для запуска и отслеживания ваших сессий Cursor.',
  cursorKeyRemovable: 'Ключ можно удалить на этой странице в любой момент.',
  cursorKeySaved: 'Ключ сохранён {{date}}',
  cursorChooseModel: 'Выберите модель по умолчанию',
  cursorChooseModelHelp:
    'С этой моделью начинают работу новые агенты Cursor. Для каждого агента её можно изменить.',
  cursorModelLocked: 'Станет доступно после подключения Cursor',
  cursorModelFallback: 'Используется, если у агента не выбрана своя модель.',
  done: 'Готово',
  close: 'Закрыть',
  pairingInvalid: 'Код привязки неверный, истёк или уже использован.',
  lookupFailed:
    'Не удалось проверить код. Проверьте код и подключение к интернету и попробуйте ещё раз.',
  approveFailed: 'Не удалось подключить компьютер. Попробуйте ещё раз.',
  machineConnected: 'Компьютер подключён',
  pairingDescription:
    'Подключите агента, который работает на вашем компьютере.',
  pairingFinishing:
    'Компьютер подключён. Программа roxd завершит привязку сама.',
  tryAnotherCode: 'Ввести другой код',
  confirmCode:
    'Проверьте, что этот код совпадает с кодом, который показала программа roxd.',
  approveAccount:
    'Компьютер будет подключён к аккаунту {{account}}. Подтверждайте только код, который вы сами получили в RoxD: по чужому коду его владелец сможет видеть работу ваших агентов.',
  requestedName: 'Запрошенное название:',
  host: 'Адрес компьютера:',
  expiresIn: {
    one: 'Действует ещё {{count}} минуту',
    few: 'Действует ещё {{count}} минуты',
    many: 'Действует ещё {{count}} минут',
    other: 'Действует ещё {{count}} минуты',
  },
  share: 'Доступ',
  sharePrivate: 'Личный',
  sharePrivateDescription:
    'Запускать агентов на этом компьютере можете только вы.',
  shareTeam: 'Командный',
  shareTeamDescription:
    'Запускать агентов на этом компьютере может вся команда.',
  shareTeamUnavailable:
    'Чтобы открыть доступ, создайте команду или вступите в неё.',
  allowBypass: 'Разрешить работу без запроса разрешений',
  bypassOff:
    'Если выключено, каждый агент на этом компьютере спрашивает разрешение. Позже это можно изменить в разделе «Компьютеры».',
  bypassWarning:
    'Агенты смогут выполнять команды и менять файлы на этом компьютере без подтверждения. Включайте, только если доверяете всем, кто может создавать здесь агентов.',
  lookingUp: 'Проверяем код привязки',
  pairingCode: 'Код привязки',
  newCodeHelp:
    'Программа уже настроена? Нажмите P в roxd, чтобы получить новый код.',
  approve: 'Подтвердить',
  approving: 'Подтверждаем…',
  lookUp: 'Проверить код',
  setupSteps: 'Шаги подключения компьютера',
  installRoxd: 'Установите roxd',
  installSoon:
    'Программа roxd ещё не вышла. Здесь появится команда для установки.',
  alreadyRunsRoxd: 'roxd уже запущен?',
  installUnix: 'В macOS или Linux выполните в терминале:',
  installWindows: 'В Windows выполните в PowerShell:',
  updateRoxd: 'Чтобы обновить roxd, выполните эту команду ещё раз.',
  runRoxd: 'Запустите roxd',
  runRoxdHelp:
    'Откройте терминал в папке, где roxd будет хранить настройки, и выполните:',
  quickstartHelp:
    'В Quickstart выберите агента, рабочую папку и доступ, затем нажмите «Create and pair». Не закрывайте roxd.',
  enterCode: 'Введите код привязки',
  enterCodeHelp:
    'Введите код из терминала, чтобы проверить и подключить этот компьютер.',
};
