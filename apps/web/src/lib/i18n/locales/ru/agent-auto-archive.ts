/** Auto-archive settings and an archived agent session's footer. */
export default {
  title: 'Автоархивация',
  description:
    'Архивная сессия пропадает из списка, но остаётся в архиве, откуда её можно вернуть. Возвращённая сессия больше не архивируется автоматически.',
  pullRequestsMerge: 'После слияния запросов на слияние',
  pullRequestsMergeDescription:
    'Когда все связанные запросы на слияние закрыты и хотя бы один слит',
  sessionCloses: 'После закрытия сессии на компьютере',
  sessionClosesDescription:
    'Когда запущенная сессия закрывается вручную — например, при закрытии вкладки Herdr',
  archived: 'Эта сессия в архиве',
  archivedWhenPullRequestsMerged:
    'Автоматически архивирована после слияния запросов на слияние',
  archivedWhenSessionClosed:
    'Автоматически архивирована после закрытия сессии на компьютере',
  unarchiveToContinue:
    'Разархивируйте её, чтобы переименовать сессию или отправить сообщения.',
  unarchiving: 'Разархивация…',
};
