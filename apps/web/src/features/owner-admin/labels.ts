import type { OwnerReason } from './client';

/** Readable names for wire values. An unknown value is shown as it came. */
type Labels = Readonly<Record<string, string | undefined>>;

const labelFrom =
  (labels: Labels) =>
  (value: string): string =>
    (Object.hasOwn(labels, value) ? labels[value] : undefined) ?? value;

export const REASON_LABELS: Readonly<Record<OwnerReason, string>> = {
  account_management: 'Управление аккаунтом',
  entitlement_change: 'Изменение тарифа или прав',
  access_review: 'Проверка доступа',
  security_review: 'Проверка безопасности',
  incident_response: 'Разбор сбоя',
  privacy_request: 'Запрос о личных данных',
  policy_change: 'Изменение правил',
};

export const reasonName = labelFrom(REASON_LABELS);

export const planName = labelFrom({
  free: 'Free',
  rox_pilot: 'Rox Pilot',
  premium: 'Pro',
  business: 'Business',
  max: 'Max',
});

export const saleName = labelFrom({
  open: 'Продаётся',
  closed: 'Продажа закрыта вами',
  price_not_charged_yet: 'Не продаётся: новая цена не заведена',
  free: 'Бесплатный',
});

export const windowName = labelFrom({
  '5h': '5 часов',
  '24h': '24 часа',
  '7d': '7 дней',
  '30d': '30 дней',
  unlimited: 'всё время',
});

export const accountStatusName = labelFrom({
  active: 'Активен',
  pending: 'Ждёт подтверждения',
  suspended: 'Приостановлен',
  closed: 'Закрыт',
});

export const companyStatusName = labelFrom({
  none: 'Не связан с компанией',
  linked: 'Связан с компанией',
  suggested: 'Есть подходящая компания, связь не подтверждена',
  ambiguous: 'Подходит несколько компаний',
  conflict: 'Данные о компании противоречат друг другу',
});

export const companyStateName = labelFrom({
  PILOT: 'Пробный период',
  ENTERPRISE: 'Корпоративный договор',
});

export const subscriptionPolicyName = labelFrom({
  open: 'Любой',
  approval: 'После одобрения',
  closed: 'Никто новый',
});

export const roleName = labelFrom({
  owner: 'Владелец',
  admin: 'Администратор',
  member: 'Участник',
});

export const deviceName = labelFrom({
  ios: 'iPhone или iPad',
  ios_calls: 'Звонки на iPhone',
  android: 'Android',
});

export const invitationStateName = labelFrom({
  pending: 'Ждёт ответа',
  accepted: 'Принято',
  expired: 'Срок истёк',
  cancelled: 'Отменено',
  conflict: 'Не применилось: данные аккаунта или команды успели измениться',
});

export const deliveryStateName = labelFrom({
  queued: 'В очереди',
  sending: 'Отправляется',
  sent: 'Отправлено',
  failed: 'Не отправлено',
  unknown: 'Отправка прервалась, дошло ли письмо, неизвестно',
});

/** What an audit event did, or the area a change belongs to. */
const AUDIT_ACTIONS = {
  session: 'Вход в панель',
  audit: 'Просмотр журнала',
  preview: 'Проверка изменения',
  execute: 'Применение изменения',
  download: 'Скачивание выгрузки',
  issue_audit_export: 'Выпуск выгрузки журнала',
  revoke_export: 'Отзыв выгрузки',
  revoke_owner: 'Отзыв владельца',
  read: 'Просмотр',
  overview: 'Просмотр обзора',
  directory: 'Люди, приглашения, тарифы',
  membership: 'Команды и участники',
  policy: 'Правила доступа',
  services: 'Настройки сервисов',
  capacity: 'Мощность',
  supply: 'Источники и пулы',
  allocations: 'Лимиты аккаунтов',
  plans: 'Тарифы',
  team_limits: 'Лимиты команд',
  defaults: 'Настройки по умолчанию',
  admins: 'Доступ в эту панель',
  feed: 'Новостная лента',
} as const;

/** Actions the server accepts as a journal filter. */
export const AUDIT_ACTION_OPTIONS = Object.entries(AUDIT_ACTIONS);

export const auditActionName = labelFrom(AUDIT_ACTIONS);

export const auditOutcomeName = labelFrom({
  started: 'Начато',
  allowed: 'Разрешено',
  applied: 'Применено',
  replayed: 'Уже было применено, повтор ничего не изменил',
  unauthorized: 'Нет входа',
  forbidden: 'Нет доступа',
  attribution_rejected: 'Отклонено: не подтверждён источник запроса',
  invalid_request: 'Отклонено: неверные данные',
  method_not_allowed: 'Отклонено: такой запрос не поддерживается',
  last_owner: 'Отклонено: нельзя убрать последнего администратора',
  owner_unavailable: 'Сервер не смог выполнить запрос',
  conflict: 'Отклонено: данные успели измениться',
  not_found: 'Не найдено',
});
