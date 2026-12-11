# Rox Account System — Аудит As-Is (RX-00)

Дата сверки: 2026-12-11
Источник контекста: сессия OMP `01a261ea-fe8d-75ba-a1e7-f8cde3b33833`, локальные репозитории, DNS `rox.one` и живой стенд `rox-one-node` (`app.rox.one`).

## 1. Репозитории, ревизии и созданные linked worktrees

| Репозиторий | Базовая ветка / SHA | Созданный worktree | Ветка реализации | Назначение |
|---|---|---|---|---|
| `id-2/0-macro` | `origin/rox/production-deploy` (`bf175bf8f0`) | `/Users/t/Git/_worktrees/0-macro-feat-rox-account-system` | `feat/rox-account-system` | **Актуальная база, развёрнутая на `app.rox.one`.** Построена поверх `origin/main` (`6d6de5ef92`, на 330 коммитов новее `deploy/rox-node`). Содержит Resend SMTP (`no-reply@rox.one`), провайдер ИИ `rox` (`https://api.rox.one/v1`, `rox/rox-r1-max`), русский UI входа/онбординга, убранный Stripe Pro/trial из онбординга, `docs/guides/production-rox-one.md`. |
| `agisota/omniroute-ops` | `main` (`7b799aaa`) | `/Users/t/Git/_worktrees/omniroute-ops-feat-rox-account-inference` | `feat/rox-account-inference` | Core управления пользователями, ключами, биллингом и observability шлюза (`packages/core/src/*`). |
| `rox-one/rox-one-web` | `main` (`ef857e5`) | `/Users/t/Git/_worktrees/rox-one-web-feat-rox-account-profiles` | `feat/rox-account-profiles` | Статический сайт `rox.one` (предсобранные страницы + `404.html`). |

### Ключевые расхождения `origin/rox/production-deploy` vs `origin/deploy/rox-node` (`2a9080e87b`) / `origin/rox/work` (`097d1178f7`)
- Имена крейтов в `production-deploy` — `macro_*` (`macro_db_client`, `macro_user_id`, `macro_auth`, `macro_cache_client`), а не `rox_*`.
- `new_personal_account_roles` (выдача ролей Premium новым личным аккаунтам) присутствует только в `deploy/rox-node`/`rox/work`; в `production-deploy` новые личные аккаунты получают только `self_serve` (`services/authentication_service/src/service/user/create_user.rs:68-73`).
- `ROX_SESSION_COOKIE_SCOPE=host-only` (`__Host-*`) присутствует в `deploy/rox-node`/`rox/work`, но отсутствует в `production-deploy` (`crates/macro_auth/src/constant.rs`).

## 2. Фактическая матрица ресурсов (подтверждено по коду и стенду `rox-one-node`)

| Ресурс | Владелец | Плательщик | Фактическое значение | Единица | Период | При превышении | Источник | Где проверено |
|---|---|---|---|---|---|---|---|---|
| Учётная запись (`macro_user`, `User`) | Человек (`macro_user.id` UUID, `User.id = macro\|<email>`) | — | 1 `macro_user`, ≥1 `User` | шт. | бессрочно | `User.id` завязан на email; нет неизменяемого `account_id` | `crates/macro_db_client/src/user/create_user.rs` | Код `bf175bf8f0` |
| Роли нового личного аккаунта | Профиль (`RolesOnUsers`) | — | Только `self_serve` | роли | бессрочно | Без `read:professional_features` применяются лимиты Free | `services/authentication_service/src/service/user/create_user.rs:68-73` | Код `bf175bf8f0` |
| Встроенный ИИ — enforcement / billing | Пользователь / место Team | Пользователь / владелец Team | `ENABLE_AI_USAGE_ENFORCEMENT` не задан (`false`); `ENABLE_AI_USAGE_BILLING` не задан (`false`) | флаг | — | Лимиты не блокируют запросы | `crates/ai_usage/src/config.rs`, live `macro-authentication-service-1` | Код + live env |
| Встроенный ИИ — нормы в env | Пользователь / место Team | Пользователь / владелец Team | Free: 500 ¢ ($5), Premium: 1500 ¢ ($15), Max: 15000 ¢ ($150), overage markup: 25% | центы USD | Free: мес. UTC; платные: период подписки | Не применяется при `enforcement=false` | Live `macro-authentication-service-1` env | Live env (без секретов) |
| Устаревшая квота документов / чата | Профиль | — | 10 документов, 10 сообщений (`MAXIMUM_USER_QUOTA`) | шт. | бессрочно | При `read:professional_features` возвращает `204`; байты не считает | `crates/user_quota/src/lib.rs` | Код `bf175bf8f0` |
| Хранилище файлов | Документ / коллекция | Оператор стенда | SeaweedFS (`macro-minio-1`, `http://minio:8333`), квоты 1 ТБ / 10 ГБ отсутствуют | байты | — | Нет квотирования по байтам | `crates/documents/src/outbound/s3_upload_url.rs`, `docker ps` | Код + live `docker ps` |
| Почта `@rox.one` | Пользователь | Оператор | `rox_mailbox_writes_enabled=false`; `email_service` использует `SMTP_HOST=mailpit`; `authentication_service` шлёт OTP через `smtp.resend.com:587` (`no-reply@rox.one`) | ящик | бессрочно | Входящий защищённый адаптер `inbound.rs` отсутствует | `services/email_service/src/config.rs`, live env | Код + live env |
| Организация (`Team`) | Владелец Team | Владелец Team | 1 Team на `User.id`, 50 email-приглашений / 24 ч, CRM + общий канал, ссылки `/app/team-invite?link=…` | шт. | 24 ч | Уникальный индекс `one_team_per_user` | `crates/teams/src/domain/team_service.rs` | Код `bf175bf8f0` |
| API-ключи приложения | Пользователь | — | До 20 ключей | шт. | бессрочно | Отказ при превышении лимита | `crates/user_api_key/src/domain/service.rs` | Код `bf175bf8f0` |
| API-ключи OmniRoute (`api.rox.one/v1`) | Пользователь Core | Оператор шлюза | Автовыпуск при регистрации отсутствует; в `omniroute-ops` жёстко заданы `SIGNUP_CREDIT_CENTS=20000`, `SELF_SERVICE_SIGNUP_CREDIT_CENTS=10000`, `MONTHLY_TOPUP_CENTS=10000` (Telegram ID) | центы USD | единовременно / мес. | Требует `rox_pilot` без субсидий и `(issuer, account_id)` | `omniroute-ops/packages/core/src/{types,identity,ledger}.ts` | Код `7b799aaa` |
| Google Drive (пилот) | Владелец (`ROX_DRIVE_EXPECTED_OWNER`) | Владелец диска | Не подключён; `storage_capacity_verified=false` | байты | — | Требуется OAuth `drive.file` и проверка `about.get` / `permissionId` | RX-10 | Внешне неподтверждено |

## 3. DNS, TLS и маршрутизация `rox.one`

| Хост | DNS (проверено 2026-12-11) | HTTP / TLS | Обработчик |
|---|---|---|---|
| `rox.one` | NS: `ashley.ns.cloudflare.com`, `lakas.ns.cloudflare.com`; A: `176.99.150.44`; MX: `route{1,2,3}.mx.cloudflare.net` (Cloudflare Email Routing); SPF: `include:_spf.mx.cloudflare.net ~all`; DMARC: `p=quarantine` | Прямой HTTPS таймаут с локальной сети | `rox-one-web` / внешний прокси |
| `app.rox.one` | A: `172.64.80.1` (Cloudflare Tunnel `rox-one-app`) | HTTP/2 200 (`/app/`, `/auth/health`), `via: 1.1 Caddy` | Caddy (`macro-proxy-1`) → сервисы Rust + SolidJS |
| `api.rox.one` | A: `172.64.80.1` (Cloudflare) | HTTP/2 307 → `/dashboard`, HSTS + строгий CSP | OmniRoute v3.8.54 + Core |
| `mail.rox.one` | A/CNAME отсутствуют | Не резолвится | Почтовый хост не развёрнут; MX ведёт в Cloudflare Email Routing |
| `gateway.rox.one` | A: `192.0.2.1` | — | Заглушка TEST-NET-1 |
| `status.rox.one` | A: `104.21.37.190`, `172.67.212.108` | Cloudflare | Мониторинг |

## 4. Критические проблемы до исправлений

1. **Служебное доверие к домену `@rox.one` (RX-01):** 19 вхождений `is_macro_staff` (`crates/macro_user_id/src/user_id.rs`, `crates/agent_egress/src/domain/model.rs`, `crates/email`, `crates/gtm_invite`, `crates/system_status`) + `signup_policy`.
2. **Обход Passkey и незащищённый assertion (RX-02):** `passwordless_callback.rs:136-139` выдаёт полноценные access/refresh cookies сразу после кода; `passkey.rs` не проверяет криптографическую подпись WebAuthn и хранит passkey только в Redis; `FRONTEND_ORIGIN=https://localhost:8090` на живом стенде; отсутствует `ROX_SESSION_COOKIE_SCOPE=host-only`.
3. **Разрозненные имена (RX-03):** нет единого реестра `handles` для пользователей, Team, броней с TTL и маршрутов `rox-one-web`.
4. **Нет transactional outbox активации и идемпотентной выдачи ресурсов (RX-04).**
5. **Окружение тестов `omniroute-ops`:** `better-sqlite3@11.10.0` не собирается под `node@26.14.0` (`v8::Object::GetPrototype` удалён), а локальный `node@24` сломан из-за отсутствующей `libsimdjson.34.dylib`.
