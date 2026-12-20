/** Watching and taking over an agent teammate's computer screen. */
export default {
  viewScreen: 'Посмотреть экран',
  /** The agent is in a listening session, hearing its computer's sound. */
  listening: 'Слушает',
  screen: 'Экран',
  desktopTitle: 'Рабочий стол агента «{{name}}»',
  desktopTitleUnknown: 'Компьютер',
  screenTitle: 'Экран агента «{{name}}»',
  screenChipUnknown: 'Экран компьютера',

  statusConnecting: 'Подключение',
  statusLive: 'В эфире',
  statusReconnecting: 'Переподключение',
  statusWaking: 'Пробуждение',
  statusTurningOn: 'Включение',
  statusAsleep: 'Спящий режим',
  statusEnded: 'Завершено',
  youAreDriving: 'Вы управляете',
  youAreDrivingElsewhere: 'Вы управляете в другой вкладке',
  takeOverHere: 'Перехватить здесь',
  someoneIsDriving: 'Управляет {{name}}',
  agentWaitsWhileYouDrive:
    'Вы управляете · агент «{{name}}» ждёт доступа к компьютеру',
  agentWaitsWhileYouDriveShort: 'Вы управляете',
  agentWaits: 'Агент «{{name}}» ждёт доступа к компьютеру',
  agentStillWorking: 'Агент «{{name}}» не на паузе и продолжает работу',

  takeOver: 'Перехватить управление',
  takeOverAgain: 'Снова перехватить управление',
  takeControlQuestion: 'Перехватить управление?',
  takeControlDescription: 'Агент «{{name}}» приостановит работу на компьютере.',
  takeControl: 'Перехватить',
  controlLostReconnecting:
    'Соединение потеряно во время управления. Переподключение…',
  controlLostReleased:
    'Соединение восстановлено. Вы больше не управляете компьютером.',
  controlLostTakenBy: 'Соединение восстановлено. Сейчас управляет {{name}}.',
  controlLostLapsed:
    'Вы больше не управляете компьютером: управление завершилось из-за отсутствия действий.',
  controlTakenBy:
    'Вы больше не управляете компьютером: сейчас управляет {{name}}.',
  controlLostAgentResumed:
    'Вы больше не управляете компьютером: агент «{{name}}» не смог остаться на паузе и вернул себе доступ.',
  someoneElse: 'Кто-то другой',
  dismissControlLost: 'Закрыть',
  takingOver: 'Перехват управления…',
  handBack: 'Вернуть управление',
  holdEscToHandBack: 'Удерживайте Esc, чтобы вернуть управление',
  holdEscToHandBackShort: 'Удерживайте Esc',
  leaveKeyboardHint: 'Ctrl+Alt+Shift — освободить клавиатуру',
  leaveKeyboardHintMac: 'Control+Option+Shift — освободить клавиатуру',
  leaveKeyboardHintShort: 'Ctrl+Alt+Shift — выход',
  leaveKeyboardHintShortMac: 'Control+Option+Shift — выход',
  keyboardFor: 'Клавиатура для рабочего стола агента «{{name}}»',
  stopWatching: 'Остановить просмотр',
  popOut: 'Открыть в отдельном окне',
  close: 'Закрыть',
  onlyManagersCanTakeOver:
    'Перехватывать управление могут только владельцы и администраторы',

  handBackTitle: 'Вернуть управление агенту «{{name}}»',
  handBackDescription:
    'Агент «{{name}}» снова получит управление и продолжит работу.',
  cancel: 'Отмена',

  connectingTitle: 'Подключение к рабочему столу агента «{{name}}»',
  connectingHint: 'Обычно занимает меньше 3 секунд.',
  reconnectingTitle: 'Переподключение…',
  wakingTitle: 'Пробуждение компьютера…',
  turningOnTitle: 'Включение компьютера агента «{{name}}»…',
  turningOnHint:
    'Обычно около 20 секунд. Рабочий стол появится, когда компьютер запустится.',
  wakingHint:
    'Компьютер агента «{{name}}» находился в спящем режиме. Рабочий стол появится, когда он выйдет из сна.',
  reconnectingHint:
    'Показан последний кадр. Агент «{{name}}» продолжает работу.',
  reconnectingHintNoPicture: 'Агент «{{name}}» продолжает работу.',
  rateLimitedTitle: 'Переподключение приостановлено на минуту',
  rateLimitedHint:
    'Слишком много попыток за короткое время. Агент «{{name}}» продолжает работу.',
  asleepTitle: 'Компьютер агента «{{name}}» в спящем режиме',
  asleepHint: 'Включение займёт около 20 секунд.',
  turnOn: 'Включить',
  turnOnFailed: 'Не удалось включить компьютер. Попробуйте снова.',
  deniedTitle: 'Вы не можете просматривать экран агента «{{name}}»',
  deniedHint:
    'Просматривать компьютер агента могут только участники его команды.',
  rolloutDisabledTitle: 'Компьютеры не включены для этого аккаунта',
  endedStoppedTitle: 'Просмотр остановлен',
  endedIdleTitle: 'Закрыто, пока вкладка была скрыта',
  endedRevokedTitle: 'У вас больше нет доступа к этому экрану',
  endedDeletedTitle: 'Этот компьютер был удалён',
  endedFailedTitle: 'Не удалось подключиться к экрану',
  endedTooManyScreensTitle:
    'Открыто слишком много экранов для этого компьютера',
  endedTooManyScreensHint: 'Закройте один из них и попробуйте снова.',
  endedRateLimitedTitle: 'Не удалось переподключиться: слишком много попыток',
  endedRateLimitedHint: 'Подождите минуту и попробуйте снова.',
  endedDidNotStartTitle: 'Компьютер агента «{{name}}» не ответил',
  viewAgain: 'Снова открыть экран',
  tryAgain: 'Повторить попытку',

  noticeDriverBusy: 'Сейчас управляет кто-то другой',
  noticeDriveNotAllowed:
    'Вы можете смотреть, но перехватывать управление могут только владельцы и администраторы',
  noticeInputFailed: 'Компьютер не принял этот ввод',
  noticeSourceUnavailable: 'Экран закрылся. Переподключение…',
  noticeTunnelFailed:
    'Не удалось подключиться к экрану компьютера. Переподключение…',
  noticeTooManySockets:
    'Открыто слишком много экранов для этого компьютера. Закройте один и попробуйте снова.',
  noticeUnknown: 'Не получилось. Попробуйте снова.',
  noticePasteUnsupported:
    'Не удалось вставить: буфер обмена компьютера поддерживает только символы западноевропейских алфавитов. Введите текст вручную.',
  noticeTakeOverUnavailable:
    'Не удалось проверить права на перехват управления; попробуйте снова.',
  noticeAgentNotPausable:
    'Не удалось поставить агента на паузу на этом компьютере, поэтому сейчас нельзя перехватить управление.',

  modeView: 'Просмотр',
  modeTouch: 'Касание',
  modeScroll: 'Прокрутка',
  oneFingerGestures: 'Жесты одним пальцем',
  keys: 'Клавиши',
  hideKeys: 'Скрыть клавиши',
  hintView: 'Один палец — панорамирование. Два пальца — масштаб.',
  hintTouch:
    'Нажатие — клик, перетаскивание — перемещение. Два пальца меняют только ваш масштаб.',
  hintScroll:
    'Перетаскивайте, чтобы прокрутить страницу агента «{{name}}». Два пальца меняют только ваш масштаб.',
  zoomIn: 'Увеличить',
  zoomOut: 'Уменьшить',
  fit: 'По размеру',
  zoomPercent: '{{percent}}%',
  typeToSend: 'Введите текст для отправки агенту «{{name}}»',
  sendText: 'Отправить',
  keyEscape: 'Esc',
  keyTab: 'Tab',
  keyControl: 'Ctrl',
  keyAlt: 'Alt',
  keyEnter: 'Enter',
  keyBackspace: 'Delete',
  keyLeft: 'Влево',
  keyUp: 'Вверх',
  keyDown: 'Вниз',
  keyRight: 'Вправо',
};
