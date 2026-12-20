---
title: Rox Account State Contract - Plan
type: feat
date: 2026-12-16
topic: rox-account-state-contract
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Rox Account State Contract - Plan

## Goal Capsule

- **Objective:** Every Rox account has one authoritative state contract — lifecycle stage, effective entitlements, and each required resource's readiness — that users, AI admission, key provisioning, and the owner console all read and act through, so no account appears ready or entitled when the underlying system has not confirmed it.
- **Means:** A single contract with desired and observed state, delivered in three phases: truthful visibility and safe failures, then one transition/entitlement authority, then declarative reconciliation.
- **Product authority:** This plan owns the account-state contract and its end-to-end behavior. The existing owner-admin plan (`docs/plans/2026-12-15-0155-feat-rox-owner-admin-plan.md`) remains authoritative for policy authoring, owner console scope, reporting, capacity, and billing semantics; this plan does not create a second policy system.
- **Execution profile:** Several ordered PRs across Rox, OmniRoute Core, and the model gateway; the implementing executor owns integration and verification, and each deployment gate below must be live before dependent cutovers.
- **Open blockers:** None for planning. Production configuration (Core URL/token, feature flags, owner bindings) and Core/gateway change status are verified before rollout, not assumed from the repository.

---

## Product Contract

### Summary

Rox gets one account-state contract that connects registration, effective plan and limits, model access, key provisioning, and owner controls. Delivery starts with truthful visibility and safe failures, then converges on one authority for transitions and entitlements and a desired/observed reconciliation loop.

### Problem Frame

The account model is split across several partial truths. The cabinet and owner console apply manual owner plan assignments to effective entitlement, while AI billing still derives the tier from roles alone; the published owner policy grid has no runtime consumer; the default model key is issued without plan-derived limits, and the local key API relies on Core to keep the internal default key secret; built-in AI still uses a shared deployment gateway key; and SSO or an alternate passkey path can leave an account pending or partially active without provisioning operations. Users can therefore see access or a key that enforcement does not recognize, while the owner can change a plan and see a different answer in runtime.

Existing owner-admin work present in `origin/main` (PR1, PR2, PR5–PR9; the plan file itself is present only in the local working copy) is a strong base, not a substitute for this contract: it provides policy, directory, lifecycle, reporting, and console surfaces, but those surfaces are not reduced to one state authority. The cost is invisible or contradictory account state, failed or duplicated provisioning, and owner actions without a confirmed effect.

### Key Decisions

- **Один сквозной контракт состояния аккаунта.** (session-settled: user-directed — chosen over narrower activation-only, entitlements-only, or owner-admin-delta slices: the inconsistencies share one root, so fixing a single area would leave the others disagreeing.) Governs R1–R26.
- **Фазовая последовательность 3 → 2 → 1.** (session-settled: user-directed — chosen over starting directly with the dispatcher or the declarative layer: truthful visibility and safe failures ship first, then one transition/entitlement authority, then declarative desired/observed reconciliation.) Governs R26.
- **Один владелец эффективных прав.** UI, AI admission, key provisioning, and owner console read the same effective entitlement result computed from roles, paid seats, owner assignments, and published policy; a service may cache it but not re-derive a different answer. Governs R10–R14.
- **Жизненный цикл и готовность ресурсов независимы.** An account can be active while a resource (key, quota, mailbox, drive) is not ready; "active" never implies "AI ready", and unknown confirmation fails closed. Governs R3–R5, R15, R18.
- **Секрет внутреннего ключа не покидает сервер на уровне Rox.** The user-facing Rox API refuses to list, claim, or reveal the default internal inference key; Core's behavior is a second guard, not the only one. Governs R16, R17.
- **Существующие аккаунты входят в контракт.** Reconciliation detects and repairs accounts whose effective rights, status, or key state diverge from the contract; repairs are idempotent. Governs R21–R23.
- **Owner-admin план остаётся источником политик и владельческих функций.** This plan supplies the account contract those surfaces use and does not redefine policy authoring, capacity forecasting, reporting, or billing. Governs R12, R20.

```mermaid
flowchart TB
  IN[Вход: OTP+Passkey, SSO, приглашение, агент] --> C[Контракт состояния аккаунта]
  OWN[Действия владельца] --> C
  C -->|этап жизни и права| ADM[Допуск ИИ и лимиты]
  C -->|желаемые ресурсы и статусы| PROV[Выдача ключа и ресурсов]
  C -->|состояние и объяснение| UI[Кабинет пользователя]
  C -->|желаемое и наблюдаемое| OPS[Админка владельца]
  PROV --> CORE[OmniRoute Core / шлюз]
  ADM --> CORE
  CORE -->|квитанции и подтверждения| C
  REC[Сверка] --> C
```

### Actors

- A1. Новый или приглашённый пользователь — проходит подтверждение личности и активацию, видит честное состояние своих прав и ключей.
- A2. Существующий пользователь — его права, ключи и ресурсы должны быть приведены к контракту без потери доступа.
- A3. Владелец платформы Rox — назначает права, управляет жизненным циклом и ключами, видит расхождения и подтверждённые результаты.
- A4. Сервисы Rox — принимают решения об активации, правах, допуске ИИ, выдаче ключа и показывают состояние пользователю и владельцу.
- A5. OmniRoute Core и шлюз моделей — подтверждают привязку аккаунта, выпуск и применение ключа, квоты и политики.

### Requirements

**Контракт состояния и переходы**

- R1. У каждого аккаунта есть один авторитетный контракт состояния, объединяющий этап жизни (`pending`, `active`, `suspended`, `closed`), эффективные права и требования к ресурсам; все продуктовые поверхности читают его, а не вычисляют собственное представление независимо.
- R2. Переходы этапа жизни и изменение прав проходят через один набор разрешённых переходов; каждый переход фиксирует инициатора, основание, время и результат, а повтор операции не создаёт второй аккаунт, ключ, начисление или новое состояние.
- R3. Активность аккаунта означает завершение обязательных проверок личности и аккаунта; она не означает готовность ресурсов. Статус каждого ресурса (ключ, квота, почта, диск, календарь и другие обязательные для аккаунта) виден отдельно и не подменяется общей отметкой «готово».
- R4. Если для решения о доступе или праве нет достоверных данных — неизвестное сопоставление плана, неподтверждённая квота, отсутствующий или недоступный ответ Core — это не считается разрешением; система отказывает в соответствующем доступе и показывает причину, оставляя доступными функции, не зависящие от этого решения.
- R5. Контракт различает отсутствие данных, пустое значение и подтверждённое отрицательное состояние; неизвестность показывается как неизвестность, а не как ноль или успех.

**Вход, активация и единый путь**

- R6. Все пути создания и входа — самостоятельная регистрация с кодом и Passkey, SSO, приглашение владельца и агентский сценарий — сходятся в один activation path и создают одинаковые обязательства по активации и provisioning; ни один путь не оставляет аккаунт молча в `pending` или частично активным.
- R7. SSO-вход не обходит общий activation gate: подтверждённая провайдером почта может засчитываться как шаг подтверждения почты, но аккаунт не становится активным, пока не выполнены обязательные для этого способа входа проверки; при невозможности завершить активацию (например, отсутствует допустимый handle) аккаунт остаётся в явном состоянии с причиной и следующим шагом.
- R8. Незавершённая регистрация или активация не даёт доступа к моделям и внутреннему ключу; успешное завершение ставит все обязательные provisioning-операции ровно один раз, а альтернативный passkey-путь не может пропустить их.
- R9. Пользователь видит, какой шаг активации или проверки остался и как его завершить; владелец видит тот же статус и причину без доступа к серверным логам или базе.

**Права, тарифы, лимиты и модели**

- R10. Эффективные права аккаунта вычисляются в одном месте из всех действующих оснований — ролей, оплаченных мест, ручных назначений владельца и опубликованной политики — и включают как минимум тариф, доступные каналы и модели, лимиты и окна, а также версию и время вступления в силу; кабинет, админка, допуск ИИ и выдача ключа используют один и тот же результат.
- R11. Ручное назначение или снятие плана владельцем меняет эффективные права и фактическое решение допуска ИИ по действующим правилам вступления в силу; оно не обязано менять оплату, роль или поле тарифа аккаунта, но обязано быть видимым и действующим во всех поверхностях.
- R12. Опубликованные правила тарифов, моделей и лимитов, включая базовую линию нового пользователя, имеют исполняемого потребителя в runtime; список моделей и квоты не могут существовать только как хардкод или только как черновик админки.
- R13. Изменение прав или тарифа доставляется в системы исполнения и подтверждается ими; до подтверждения расширения действуют прежние более узкие права, сужение применяется по правилам вступления в силу существующего owner-admin плана, а расхождение видно владельцу (см. R20).
- R14. Если аккаунт не сопоставлен ни с одной действующей политикой, он получает самый узкий безопасный базовый доступ либо отказ на ИИ с объяснимой причиной, но не наследует молча случайный тариф или модель.

**Выдача ключей и ресурсов**

- R15. Желаемые ресурсы аккаунта, включая один персональный внутренний ключ моделей по умолчанию, описаны в контракте; фактическое состояние каждого ресурса (`pending`, `ready`, `retrying`, `blocked`, `unknown`, `revoked`) хранится отдельно от желаемого и считается подтверждённым только после квитанции или ответа владеющей системы.
- R16. Внутренний ключ по умолчанию выдаётся идемпотентно при активации, получает ограничения/привязку из эффективных прав либо явный признак их отсутствия; при закрытии или приостановке аккаунта поздний выпуск не возвращает доступ.
- R17. Пользовательский API Rox не позволяет перечислить, получить или раскрыть секрет внутреннего ключа по умолчанию; это ограничение обеспечивается на стороне Rox, а не только доверием к ответу Core.
- R18. Ключ не показывается готовым до подтверждения Core или шлюза; при неконфигурированном, недоступном или медленном Core показывается явное состояние (`unconfigured`, `blocked`, `retrying`, `unknown`) с причиной, видимой владельцу, и понятным пользователю состоянием «ИИ пока недоступен», без синтетической готовности.
- R19. Встроенный ИИ и внешний API не используют общий deployment-ключ в обход учтённого контракта; каждый канал сохраняет свои права, балансы и счётчики, а встроенный ИИ получает учтённую привязку к аккаунту; переход выполняется так, чтобы существующие пользователи не теряли доступ без явного состояния и причины.

**Владелец и существующие аккаунты**

- R20. Владелец видит по каждому аккаунту желаемое и наблюдаемое состояние, расхождения между ними и доступные по owner-admin плану действия (R11–R13, R22), включая приостановку, восстановление, закрытие и управление ключом.
- R21. Существующие аккаунты с расхождением прав, статуса или ключа выявляются сверкой; владелец видит список расхождений и может инициировать безопасное исправление или повтор, а повторный проход не создаёт дубликатов и не меняет уже подтверждённое состояние.
- R22. Закрытые или приостановленные аккаунты не получают доступ через поздние provisioning-ответы; восстановление в разрешённом окне возвращает только допустимое состояние и не воскрешает отозванные ключи и согласия.
- R23. Каждая операция владельца идемпотентна по ключу действия, показывает результат по каждому затронутому компоненту и оставляет аудит основания; неопределённый исход показывает незакрытый риск, а не успех.

**Видимость, отказы и порядок работ**

- R24. Причина любого расхождения и отказа доступна пользователю в его интерфейсе и владельцу в админке без SSH; отсутствие ответа источника показывается как неизвестность с областью влияния.
- R25. Легаси-источники и документация, противоречащие контракту (устаревший endpoint квоты, runbook с неверной версией/миграцией, as-is и production guide без актуальной настройки), не участвуют в принятии решений и обновляются или помечаются как недействующие; активные инструкции описывают фактическую настройку и способ проверки.
- R26. Работа поставляется этапами в порядке: (1) правдивая видимость и безопасные отказы, (2) единый диспетчер переходов и прав, (3) декларативная сверка желаемого и наблюдаемого; каждый этап опирается на предыдущий и не оставляет временную вторую правду, которую придётся удалять.

### Key Flows

- F1. Вход и активация
  - **Trigger:** Пользователь входит через OTP+Passkey, SSO, приглашение или агентский сценарий.
  - **Actors:** A1, A4, A5.
  - **Steps:** Подтвердить личность → найти или создать неизменяемый аккаунт в `pending` → пройти единый activation gate → зафиксировать активное состояние и желаемые ресурсы → поставить provisioning-операции ровно один раз.
  - **Outcome:** Аккаунт активен либо остаётся в явном `pending`/`blocked` с причиной и следующим шагом. **Covers:** R2, R3, R6–R9, R15.
- F2. Права и запрос к ИИ
  - **Trigger:** Новый или существующий аккаунт обращается к модели, либо владелец меняет план.
  - **Actors:** A2, A3, A4, A5.
  - **Steps:** Контракт вычисляет эффективные права из всех оснований → допуск ИИ читает тот же результат → проверяет модель, канал и лимит → при изменении прав доставляет их в исполнение и получает подтверждение.
  - **Outcome:** Пользователь и runtime получают один и тот же ответ; неизвестное право не разрешает доступ; расхождение видно владельцу. **Covers:** R4, R10–R14, R19, R24.
- F3. Выдача ключа и деградация
  - **Trigger:** Активация, повтор provisioning или недоступность Core.
  - **Actors:** A1, A3, A4, A5.
  - **Steps:** Контракт содержит желаемый ключ по умолчанию → worker запрашивает выпуск и ограничения → Core/шлюз подтверждают квитанцией → статус и причина показываются пользователю и владельцу; при неконфигурированном Core фиксируется явное незавершённое состояние.
  - **Outcome:** Ключ готов только после подтверждения; секрет не покидает сервер; ошибка видима и повторяема без дубля. **Covers:** R3, R15–R18, R23, R24.
- F4. Владелец и существующие аккаунты
  - **Trigger:** Сверка находит расхождение или владелец выполняет действие над аккаунтом.
  - **Actors:** A2, A3, A4, A5.
  - **Steps:** Сопоставить желаемое и наблюдаемое → показать расхождение и последствия → выполнить безопасное действие или исправление → получить подтверждение по каждому компоненту → при закрытии/приостановке отсечь поздние эффекты.
  - **Outcome:** Аккаунт приведён к подтверждённому состоянию либо незакрытый риск показан явно; повтор не создаёт новых ключей и списаний. **Covers:** R20–R23, R25.

### Acceptance Examples

- AE1. **Covers R6–R8.** Аккаунт создан через SSO или альтернативный passkey-путь без допустимого handle. Он не становится частично активным без provisioning-операций: пользователь видит оставшийся шаг или причину, владелец видит тот же статус; после исправления handle активация завершается ровно один раз.
- AE2. **Covers R2, R8, R15.** Регистрация или повтор активации прервался после создания аккаунта. Повторный вход не создаёт второй аккаунт или вторую операцию ключа; результат сходится к одному подтверждённому состоянию.
- AE3. **Covers R10, R11, R13.** Владелец назначил тариф вручную. Кабинет, админка и допуск ИИ показывают один и тот же эффективный тариф; запрос к модели разрешается или отклоняется по нему, а не по устаревшему тарифу, вычисленному только по ролям.
- AE4. **Covers R4, R12, R14.** Опубликованная политика или базовый профиль нового пользователя задаёт доступные модели и лимит. Runtime применяет её; аккаунт без сопоставления с политикой получает безопасный отказ с причиной, а не случайную модель.
- AE5. **Covers R15, R18, R24.** Core не настроен или недоступен. Аккаунт может оставаться активным для не-ИИ функций, но ключ не показан готовым: пользователь видит «ИИ пока недоступен», владелец — конкретную причину; после настройки выпускается ровно один ключ.
- AE6. **Covers R16, R17.** Пользователь пытается получить список или секрет внутреннего ключа по умолчанию через Rox API. Локальный API Rox отклоняет перечисление, claim и раскрытие; внешний ключ пользователя остаётся отдельной сущностью со своим контуром.
- AE7. **Covers R16, R22, R23.** Аккаунт закрывают или приостанавливают во время выпуска ключа. Поздний успешный ответ Core не возвращает доступ; владелец видит незакрытый риск до подтверждения отзыва или фиксации безопасного состояния.
- AE8. **Covers R21, R23.** Сверка находит существующий аккаунт с ложной отметкой готовности ключа. Владелец запускает исправление; создаётся один подтверждённый ключ, повторный проход ничего не дублирует; статус расхождения закрывается только подтверждением.
- AE9. **Covers R24, R25.** Документация или старый endpoint квоты противоречит контракту. Решение о доступе принимается по контракту, а инструкция или endpoint помечены как недействующие либо обновлены; пользователь не видит ложный лимит.

### Success Criteria

- Ни один аккаунт или ресурс не показывается активным или готовым без подтверждения соответствующей системы; любое расхождение видно и имеет безопасное действие.
- Все пути входа и активации приводят к одному контракту; `pending` и `blocked` аккаунты имеют понятный следующий шаг, а provisioning выполняется идемпотентно.
- Кабинет, админка, допуск ИИ и выдача ключа дают согласованный ответ по правам, моделям и лимитам; ручное назначение владельца действует в runtime.
- Внутренний ключ по умолчанию не раскрывается пользовательским API Rox, а встроенный ИИ не обходит учтённые права через общий deployment-ключ.
- Существующие аккаунты сверены; повторная сверка не создаёт дублей; активные инструкции и конфигурация описывают фактическое состояние.

### How This Work Fits Together

<!-- ce-section: work-relationships -->

Этот план покрывает контракт состояния аккаунта и его исполнение. Остальная работа — текущее понимание, а не зафиксированная дорожная карта.

- Зависит от `docs/plans/2026-12-15-0155-feat-rox-owner-admin-plan.md` в части политик, владельческих полномочий, отчётности, ёмкости и биллинга; его правила остаются источником истины для этих областей.
- Разделяет с owner-admin планом идентичность аккаунта, ручные назначения, provisioning и owner console; не создаёт второй путь записи прав или ключей.
- Делает наблюдаемым фактическое исполнение требований owner-admin плана об автоматическом ключе, квоте, допуске и действиях владельца.
- Видимость и безопасные отказы могут поставляться до глубокой унификации; сверка существующих аккаунтов нужна не позднее перехода к единому диспетчеру.
- Остаётся решить в планировании: какие изменения нужны в OmniRoute Core и шлюзе (PR3–PR4 не проверялись в репозитории 0-macro), как развернуть конфигурацию и как переключать существующий трафик без разрыва доступа.

### Scope Boundaries

**В рамках работы**

- Единый контракт состояния аккаунта, lifecycle-переходы, эффективные права и статусы ресурсов.
- Сведение всех путей входа и активации к одному activation gate.
- Единый источник эффективных прав для кабинета, админки, допуска ИИ и выдачи ключей.
- Наблюдаемая выдача ключей, локальная защита внутреннего ключа по умолчанию, отказ от общего deployment-ключа в обход контракта.
- Сверка и исправление существующих аккаунтов, владельческие действия над состоянием, обновление противоречивых инструкций и легаси-путей.

**Deferred for later**

- Детальный редизайн owner-консоли, политик тарифов, прогноза мощности и отчётности сверх того, что нужно для контракта.
- Автоматическая закупка мощности и коммерческие изменения тарифов.

**Outside this product's identity**

- Создание тарифов и приём платежей, изменение договоров, вход от имени пользователя, произвольные серверные команды.
- Хранение или показ секрета внутреннего ключа пользователю или владельцу.

### Dependencies and Assumptions

- Существующий owner-admin план (`docs/plans/2026-12-15-0155-feat-rox-owner-admin-plan.md`) остаётся источником правил политик и владельческих полномочий; его код PR1, PR2, PR5–PR9 присутствует в `origin/main`, а PR3–PR4 по owner-admin плану относятся к Core и шлюзу и в этом репозитории не проверялись. Сам файл плана отсутствует в `origin/main` (untracked в локальной рабочей копии).
- OmniRoute Core и шлюз должны уметь подтверждать применение прав и квоты, а также выпуск ключа; текущий Rox-клиент не имеет метода записи policy/quota, поэтому планирование должно явно покрыть межрепозиторную границу.
- Производственная конфигурация (адрес и токен Core, флаги provisioning/issuance, owner-привязки) не хранится в репозитории; фактические значения проверяются перед включением.
- Существующие аккаунты и их история доступны для сверки; данные, которых нет, показываются как неизвестные, а не восстанавливаются предположением.
- SSO-вход подчиняется тому же activation gate; конкретный набор факторов подтверждения для SSO уточняется в planning в рамках существующих требований безопасности, но не может создавать активный аккаунт в обход контракта.

### Outstanding Questions

**Deferred to Planning**

- Какие именно изменения нужны в OmniRoute Core и шлюзе для подтверждения policy/quota и управления ключом, и в каком порядке их выкатывать вместе с Rox?
- Как переключать существующий встроенный ИИ с общего deployment-ключа на учтённые ключи без периода недоступности и без двойного учёта?
- Какая фактическая конфигурация развёртывания сейчас задаёт флаги, Core и owner-доступ и какие из них отсутствуют?
- Какие существующие аккаунты требуют немедленного исправления, а какие можно привести фоновой сверкой без ручного вмешательства?

### Sources / Research

Проверено по `origin/main` `714ec187b5c2776727952f259edbd9c17f62a2d7`; локальная рабочая копия находится на другой ветке (`feature/rox-extensions`), поэтому ссылки ниже относятся к `origin/main`.

- `docs/plans/2026-12-15-0155-feat-rox-owner-admin-plan.md` — родительский план политик, owner console, ключей, lifecycle и требований R1–R67; в `origin/main` отсутствует (untracked локально).
- `docs/plans/2026-12-15-2312-fix-rox-sponsorship-enforcement-gaps-plan.md` — узкий follow-up по спонсорству; явно исключает пересмотр квот и допуска Core.
- Статусы аккаунта и активация: `crates/rox_db/rox_db_client/src/user/account.rs:16-30`, `services/authentication_service/src/service/activation.rs:153-164,358-370`, `services/authentication_service/src/api/login/passkey.rs:635-672`.
- SSO без активации: `services/authentication_service/src/api/login/sso.rs:133-138,275-294`; вызовы активации только из `api/login/passkey.rs:636` и `api/registration/complete.rs:374,472`.
- Provisioning и флаги: `services/authentication_service/src/service/provisioning.rs:40-49,57-83,1841-1851,1896-1906,2190,2423,3109-3113,3206-3210,3235-3238`; `service/inference_keys.rs:35-36,91-104`.
- Расхождение эффективных прав: `crates/rox_db/rox_db_client/migrations/20261215041000_owner_assignments.sql:19-27,48-61`; `crates/billing/ai_billing/outbound/src/entitlement.rs:43-50`; `crates/billing/ai_billing/core/src/models.rs:169-181`; `services/authentication_service/src/service/owner_directory.rs:349-362`.
- Политика и доступ к моделям: `services/authentication_service/src/service/owner_policy.rs:272-276`; `crates/ai/sessions/agent_inmem/core/src/model_access.rs:20-23`; `crates/comms/ai_chat/core/src/models/model_access.rs:14-29`.
- Ключи и Core: `services/authentication_service/src/service/inference_keys.rs:154-180,669-716,1228-1236,1250-1256,1278-1296`; `apps/web/src/features/owner-admin/Keys.tsx:34-37`; `services/authentication_service/src/api/owner.rs:487-495`; `services/authentication_service/src/service/account_lifecycle.rs:244-252`.
- Общий deployment-ключ: `docs/guides/production-rox-one.md:45-48`; `crates/ai/primitives/agent_loop/src/model/router.rs:625-638`.
- Устаревшие документы: `docs/runbooks/rox-owner-admin.md:19-22`; `docs/rox-account/as-is.md:1-16,23,46-51`; `docs/guides/production-rox-one.md:45-48,126-128`; `docs/runbooks/ai-quota-enforcement.md:5-11,49-53`.

---

## Planning Contract

Product Contract preservation: Product Contract unchanged. The four deferred planning questions are resolved by KTD4, KTD7, KTD9, and the deployment checks in the Verification Contract.

### Planning Clarifications

- **Phase numbering.** The Product Contract label `3 → 2 → 1` names the three original layers in reverse order; normative execution order is R26's numbered stages 1 → 2 → 3: truthful visibility, single authority, declarative reconciliation. The Product Contract sentence saying reconciliation is needed "no later than the dispatcher" is superseded by R26: identity backfill (U2) and legacy-key cutover (U13) precede the dispatcher; declarative reconciliation and repair (U9) follow it, while security-critical existing-account breaks are repaired before the dispatcher.
- **Research baseline.** The Product Contract's Sources section cites `origin/main` `714ec187b5c2776727952f259edbd9c17f62a2d7`. The implementation base is the newer `cf464df6cc267f6238a64c59cbefb189ca9fcaa1`; structural findings were rechecked against it, but exact file lines must be re-verified at implementation start.

### Target Repositories and Baselines

Paths in the implementation units are repo-relative. Planned paths are marked as new where they do not exist today.

- **Rox:** `id-2/0-macro`, base `origin/main` `cf464df6cc267f6238a64c59cbefb189ca9fcaa1`. The local checkout `feature/rox-extensions` at `6d6de5ef...` is not the implementation base.
- **Core:** `id-2/omniroute-ops`, base `main` `c4d573b56b71764a334326e1b04b93bbffb029d9`. Parent owner-admin plan Core PR3 (`22af9998`) and PR4-core (`cd84bcca`) are prerequisites and are not yet merged into `main`.
- **Gateway:** `id-2/rox-api-omniroute`, base `main` `754544bbe66c1c0f8939b5843993faefb6ffa40d`. Parent owner-admin plan gateway PR4 (`a64e417a`, one commit behind `main`) is a prerequisite and is not yet merged.

Hard implementation prerequisite: the parent owner-admin plan file `docs/plans/2026-12-15-0155-feat-rox-owner-admin-plan.md` is absent from `origin/main` and exists only untracked locally. It must be committed to the baseline (or the R31–R35 precedence rules inlined into this plan) before U5 begins; otherwise the precedence authority cited by KTD3/KTD5 is unavailable to a clean checkout.

### Key Technical Decisions

- KTD1. **The account contract is a persisted domain service and read model, not a set of surface-local resolvers.** Rox keeps one contract for stage, generation, desired resources, observed resources, effective entitlements, and transition history; UI, admission, provisioning, and owner commands read and write it through one service. Existing `accounts`, `provisioning_operations`, `domain_outbox`, `account_lifecycle_audit`, and owner ledgers are reused through adapters; no second lifecycle status column or parallel audit system is introduced. (session-settled: user-directed — chosen over a read-only projection over existing tables plus per-surface resolvers: one persisted contract prevents divergent answers and makes transitions durable.) Cites R1–R5, R15, R20–R23.
- KTD2. **Three mergeable stages without a temporary second truth.** Work ships as truthful visibility and safe failures, then one transition/entitlement authority, then declarative reconciliation; each stage uses idempotent backfills and flags that are removed or reduced to real operational switches after cutover. No temporary role-only resolver, response-only status, or duplicate policy path survives a stage. (session-settled: user-directed — chosen over starting with the dispatcher or declarative layer: visibility and safe failures must land before later stages rely on them.) Cites R26.
- KTD3. **One versioned effective entitlement result is owned by Rox.** A new database function and service compute one result per account and instant from roles, paid seats, manual owner assignments, and published policy, using parent plan precedence R31–R35; the result includes tariff/tier, channel access, models/routes/providers, limits/windows, version, and effective time. An agent account derives its result from its linked payer account within the agent's resource scope. `owner_effective_entitlement` readers, roles-only AI tiering, binary model access, and key provisioning all move to this result; Core receives a resolved projection rather than raw owner-policy rules. An unmatched account receives a deny with reason, never a hardcoded model or role-derived tier. Cache entries carry contract version and effective instant and are revalidated at admission with a bounded TTL or authoritative version check; if freshness cannot be established, the decision fails closed. Cites R10–R14.
- KTD4. **Core and the gateway are an enforcement projection of the contract.** The existing managed contract is extended, not replaced: one atomic entitlement command writes account controls and channel policy under one monotonic account version and `effectiveAt` and returns one receipt; effective-dated versions are selected at request time; operation lookup returns the original receipt and key state; internal signed funding is validated against the effective account budget and limits, not only the caller-supplied amount; account deny/pause applies to managed internal and external traffic. The gateway forwards signed internal context and, for Rox traffic, enables a managed-only admission mode. (session-settled: user-approved — chosen over leaving Core and gateway as external prerequisites with local pending states: the contract cannot be confirmed end to end without their write and admission surfaces.) Cites R13, R19, R22, R23.
- KTD5. **One activation gate owns every entry path and persisted checkpoints.** Every path creates or finds an immutable account and calls one activation service. SSO confirms email only; Passkey enrollment remains the final gate. A missing or invalid handle persists an activation checkpoint and handle picker rather than a partial active state; the alternate passkey shortcut is removed; invitation acceptance is a hook inside activation completion. Each agent gets its own immutable account linked to its owner/payer with only its required resources. Sessions, keys, and runtime access require an active account at the current generation; unknown or unlinked identity fails closed after backfill. (session-settled: user-approved — chosen over SSO-only activation or agents as principals without their own account: both leave an entry path outside the single gate.) Cites R2, R4, R6–R9, R22.
- KTD6. **Only the owning system confirms resource readiness.** Required resources are mailbox, calendar, drive folder, quota, and one default internal key for a human account; quota, one managed internal inference key, and an optional application key for an agent. Starter content/channel are optional onboarding resources and never gate activation. The public state set includes `pending`, `ready`, `retrying`, `blocked`, `unknown`, `revoked`, and `unconfigured`; `unconfigured` is derived from missing configuration or flags and carries a reason. A resource is ready only from an owning-system receipt or read; local DB provisioners confirm local rows, while missing external verification is `unknown` or `unconfigured`, never synthetic ready. Public resource states are derived from provisioning states, flags, and receipts with a persisted reason; late effects are guarded by generation for every side-effecting resource. (session-settled: user-approved — chosen over synthetic ready for unimplemented provisioning: a synthetic ready would claim confirmation no system supplied.) Cites R3, R4, R15, R18, R22.
- KTD7. **The default internal key and built-in AI use server-side account binding.** The default key is a managed internal key; its secret is never returned to a user or owner. Built-in AI authenticates with that key identifier plus a short-lived context signed by a server-only Rox signer (issuer, account, initiator, profile, expiry, funding, job/consent when present), never with shared `ROX_API_KEY`; the signer carries a key id so rotation can overlap. BYOK stays a separate channel exempt from Rox balance. The gateway managed-only switch is off for a cohort until the same cohort's U8 signed path and U13 key migration are complete; enabling U8 and the cohort gate together avoids denying shared-key traffic before the signer ships. An unready account shows explicit AI unavailable with no silent shared-key fallback. (session-settled: user-approved — chosen over keeping shared-key fallback during migration: that would leave unattributed traffic outside the contract.) Cites R16–R19, R22.
- KTD8. **Owner operations are durable commands with per-component receipts.** The owner command ledger records the command, local transition, and outbox components; each external write component (Core account/channel policy, Core key issuance/rotation/revocation) receives pending, confirmed, or unknown independently. Gateway admission has no separate write receipt: its effect is derived from the same Core effective version and verified by request-time admission. Retries reuse `commandId`/`operationId`; an unknown outcome remains visible open risk, not success. Suspend, resume, close, and restore bump access generation; suspend and close block locally first and are shown as executed only after Core confirms the account deny. A defined delivery deadline keeps the command pending and offers an owner emergency key revocation; managed-only admission fails closed when Core is unreachable. Restore returns to the stored prior stage, issues a new-generation default key only for an active restored account, keeps passkeys but requires fresh authentication, and never revives revoked keys or consents. Payer suspend/close cascades to linked agent accounts and revokes their Core funding. (session-settled: user-approved — chosen over marking local status as success: external access can outlive local closure.) Cites R2, R20, R22, R23.
- KTD9. **Existing identities and legacy keys enter through backfill and a bounded cutover.** A repeatable backfill binds every existing human profile and agent to an immutable account and marks missing observations as unknown. Existing active/pending SSO or alternate-passkey accounts lacking Passkey or provisioning are classified and routed to the Passkey checkpoint on next authentication while preserving resources and enqueuing missing required provisioning once. Legacy unmanaged keys are upgraded only with an operator-verified fingerprint-to-account-and-purpose binding; shared, deployment, ambiguous, or unverified keys are refused upgrade and revoked/reissued instead, with binding/refusal audit. After backfill and a cutoff, unlinked identity is denied on gated surfaces with an explicit reason and no access allowlist; the owner links it through repair. The legacy quota snapshot path becomes read-only and can never grant access. Cites R4, R16, R21, R25.
- KTD10. **Runtime policy evaluation reuses the parent owner-policy engine.** Published owner-policy versions are evaluated through the existing `service/owner_policy/{model,engine,projection,windows}.rs` path, not a second policy DSL; the resolved per-account result is cached by contract version and effective instant and invalidated on publish or rollback across all Rox replicas. Policy publish/rollback transactionally enqueues resolved entitlement delivery for every matched account at the new version ahead of its effective time, and admission revalidates freshness as KTD3 requires. Future boundaries are delivered ahead of time and selected by effective time, so a narrowing does not wait for a request-time fan-out. Cites R12, R14.

### High-Level Technical Design

The diagrams describe responsibilities and confirmation boundaries, not final method signatures.

```mermaid
flowchart LR
  subgraph Rox
    Entry[OTP / SSO / invite / agent] --> Gate[Activation and transition service]
    OwnerCmd[Owner commands] --> Gate
    Gate --> Contract[(Account contract)]
    Contract --> Ent[Effective entitlement]
    Contract --> Prov[Provisioning and reconciliation]
    Ent --> Deliver[Delivery worker]
    Ent --> UI[User cabinet and owner console]
    Contract --> UI
    Signer[Server context signer] --> Builtin[Model router and built-in AI]
  end
  subgraph Runtime
    Core[Core managed contract and admission]
    GW[Model gateway]
  end
  Deliver --> Core
  Prov --> Core
  GW --> Core
  Builtin -->|signed context| GW
  Ext[External API client] -->|managed key| GW
  Core -->|receipts| Deliver
  Core -->|receipts| Prov
```

```mermaid
stateDiagram-v2
  [*] --> pending
  pending --> active: activation gate passes
  pending --> closed: owner / self / provider delete
  active --> suspended: owner suspend, generation + 1
  suspended --> active: owner resume, generation + 1
  active --> closed: close, generation + 1
  suspended --> closed: close, generation + 1
  closed --> pending: restore to prior pending stage, generation + 1
  closed --> suspended: restore to prior suspended stage, generation + 1
  closed --> active: restore to prior active stage, generation + 1
  closed --> [*]: erasure after window
  note right of active: resource readiness is independent
  note right of closed: revoked keys and consents stay revoked
```

```mermaid
sequenceDiagram
  participant O as Owner
  participant R as Rox contract
  participant D as Delivery worker
  participant C as Core
  participant G as Gateway
  O->>R: preview and execute change (commandId)
  R->>R: persist transition and outbox
  opt narrowing
    R->>R: block locally immediately
  end
  D->>C: managed entitlement (version, effectiveAt, operationId)
  C->>C: atomic account and channel policy write
  C-->>D: per-component receipt
  D->>R: record pending or confirmed
  G->>C: admission at request time
  C-->>G: effective policy at that instant
  G-->>G: deny or allow before provider
  R-->>O: desired vs confirmed, open risk if unknown
```

```mermaid
sequenceDiagram
  participant App as Built-in AI
  participant S as Server signer
  participant G as Gateway
  participant C as Core
  App->>S: context request for account and initiator
  S-->>App: internal key id and short-lived signature
  App->>G: inference with idempotency and signed context
  G->>C: resolve and reserve
  C-->>G: effective policy and quota decision
  G-->>App: response or explicit denial
```

### Resolving the Product Contract's Deferred Questions

| Deferred question | Resolution | Where |
|---|---|---|
| Which Core/gateway changes are needed and in what order? | Parent Core PR3 and gateway PR4 are the base; this plan adds one atomic effective-dated entitlement command, operation lookup/key state, internal funding validation, cohort-scoped managed-only gateway mode, and the Rox client/cutover. Core contract lands before Rox delivery; gateway mode deploys off and is enabled in the same cohort release as built-in AI. | KTD4, KTD7, U11, U12, PR3, PR5 |
| How to switch built-in AI from the shared key without double accounting? | Cohort switch after managed key, policy, and legacy-key migration are confirmed; server-signed context per request; explicit AI unavailable for unready accounts; BYOK stays separately exempt; no shared fallback; U8 and U12 enable the same cohort together. | KTD7, KTD9, U7, U8, U13 |
| What is the actual deployment configuration and what is missing? | Not stored in the repos. Verification Contract requires checking Core URL/token, gateway URL/tokens, HMAC secret, provisioning/issuance flags, and owner bindings on the target stand before enabling any gate or cutover. | Verification Contract, Definition of Done |
| Which existing accounts need immediate repair versus background reconciliation? | Backfill all known humans and agents before fail-closed gates; urgent repair only for access/security breaks; the rest is repaired by idempotent reconciliation with owner preview. | KTD9, U2, U9 |

### System-Wide Impact

- **Authentication and sessions:** access generation and stage checks affect session middleware, refresh, application keys, and all login entry paths, including SSO and agents.
- **Data and migrations:** new contract/backfill/receipt structures link existing lifecycle, provisioning, outbox, and owner ledgers; no duplicate source of status. Migrations must be rehearsed on representative existing data.
- **Billing and AI admission:** billing tier and model access stop deriving independently from roles; they read the effective entitlement. Internal funding validation moves into Core admission.
- **Key provisioning and gateway:** default key becomes a managed internal identity; user keys must be managed for lifecycle enforcement; gateway admission is the enforcement point for paused, closed, denied, and dated policies.
- **Owner and user surfaces:** both show desired versus observed, reasons, freshness, and pending/unknown risk; no surface reports an unconfirmed resource as ready.
- **Operations and docs:** legacy quota snapshots and stale runbooks stop being decision inputs; deployment flags and verification commands are documented.

### Risks and Dependencies

- **Unmerged cross-repo base:** Core PR3/PR4-core and gateway PR4 exist only on branches today. Implementation must start after those bases merge into `main`; gateway PR4 is one commit behind its `main`. Treating the branches as stable without merging risks incompatible contracts.
- **Unverified deployment configuration:** Core URL/token, gateway token, HMAC secret, feature flags, and owner bindings are not in the repositories. Any missing or equal-to-another secret value is a blocker for enabling enforcement, not a reason to fall back.
- **Legacy unmanaged keys bypass managed admission today:** until legacy keys are migrated or revoked, suspension and closure cannot promise gateway-wide cut-off. U13 migrates with verified ownership or revokes/reissues; shared/deployment/ambiguous keys are never upgraded. Gateway managed-only mode is enabled only after the cohort migration and built-in path are clean.
- **Parent plan absent from baseline:** the parent owner-admin plan is untracked locally and absent from `origin/main`. U5 must not begin until it is committed or its precedence rules are inlined; otherwise implementers lack the R31–R35 authority.
- **Backfill data quality:** existing profiles, agents, and keys may lack account links or observations. Backfill must mark missing data unknown; fail-closed gates wait for backfill completion, and unlinked identities stay denied with a visible reason and no allowlist.
- **Gateway cohort ordering:** enabling managed-only admission before the built-in signer for the same cohort denies shared-key traffic; U12 ships with the switch off and the cohort gate turns on together with U8 after U13 confirms the cohort. Cache invalidation or delivery failure for a policy publish must fail closed, not serve stale broader rights.
- **Confirmation latency and outages:** expansion and external component changes can remain pending or unknown when Core is unavailable. The UI must show open risk; retries use stable identifiers and never create duplicate keys or charges.
- **Policy scale and time boundaries:** evaluating and delivering per-account resolved policy for many policy changes needs batching/rate limits and effective-dated versions; admission must select by effective time rather than wait for a late job.
- **Local verification limit:** cross-repo Rox → Core → gateway and real provider traffic cannot be proven by unit tests alone. Staging checks with the actual services and configuration are part of done.

### Sequencing

1. Rox contract base and identity backfill; then activation gate, truthful resource/key visibility, and safe failures.
2. Core managed-contract extension; parallel Rox effective entitlement, owner lifecycle commands, managed delivery, and legacy-key migration; gateway managed-only admission deploys with the cohort switch off.
3. Built-in AI cohort cutover enables the U8 signer and U12 cohort gate together; then declarative reconciliation and repair.
4. Documentation and legacy source retirement after the new path is live.

Execution follows R26's 1 → 2 → 3 stages; the Product Contract label `3 → 2 → 1` is its reversed layer numbering, not a different order. Migration, backfill, and cutover units record a rehearsed rollback or kill-switch path before enabling their gates.

---

## Implementation Units

Target repositories and baselines are stated under Planning Contract. New paths are marked `(new)`; all other paths exist on the stated base.

### Unit Index

| Unit | Title | Primary files | Depends on |
|---|---|---|---|
| U1 | Account-state contract core and read model | `service/account_state.rs` (new), migration, `api/account_cabinet.rs`, `service/owner_directory/lookup.rs` | — |
| U2 | Legacy identity backfill | `service/account_state/backfill.rs` (new), migration/worker, `crates/rox_db/rox_db_client/src/user/create_user.rs` | U1 |
| U3 | Activation gate and entry-path convergence | `service/activation.rs`, `api/login/passkey.rs`, `api/oauth/oauth_redirect.rs`, `api/context.rs`, `decode_jwt.rs` | U1, U2 |
| U4 | Truthful credential and resource readiness | `service/inference_keys.rs`, `service/provisioning.rs`, cabinet/owner read models, web account/owner views | U1 |
| U5 | Effective entitlement authority | new DB function/service, `service/owner_policy/*`, billing/model-access crates, legacy quota route | U1 |
| U6 | Owner lifecycle and key commands | `api/owner.rs`, `service/account_lifecycle.rs`, `service/owner_change.rs`, owner web views | U1, U3, U5, U7 |
| U7 | Core client and managed delivery | `service/inference_keys.rs`, `service/provisioning.rs`, delivery worker (new), provisioning worker | U4, U5, U11 |
| U8 | Built-in AI account-bound cutover | `anthropic_gateway.rs`, `agent_loop` router/signer, `rig_engine.rs`, web built-in AI surface | U7, U12 |
| U9 | Reconciliation and safe repair | reconciliation service/worker (new), owner API/UI, `service/provisioning.rs` helpers | U4, U5, U6, U7 |
| U10 | Documentation and legacy retirement | runbooks/guides and cleanup checks | U3, U7, U8, U9 |
| U11 | Core managed entitlement and operation contract | `packages/core/src/rox-*.ts`, `keys.ts`, `store.ts`, `managed-inference.ts`, migrations/tests | Parent Core PR3/PR4-core |
| U12 | Gateway managed-only admission | `src/sse/services/roxAdmission*`, `roxIdentity.ts`, proxy/authz wiring, tests | Parent gateway PR4, U11, U13 |
| U13 | Legacy external key migration and cohort | `service/account_state/legacy_keys.rs` (new), `service/inference_keys.rs`, owner API/UI | U7, U11 |

### PR1: Rox contract base and identity backfill

Waits on: nothing.

### U1. Account-state contract core and read model

- **Goal:** Make the account contract the one persisted read/write authority for stage, generation, desired and observed resources, entitlements, and transition history.
- **Requirements:** R1, R2, R3, R5, R9, R15, R24; supports F1; covers AE2.
- **Dependencies:** None.
- **Files:** New migration under `crates/rox_db/rox_db_client/migrations/`; new `services/authentication_service/src/service/account_state.rs` (or module directory with contract/read adapters); integration with `service/activation.rs`, `api/account_cabinet.rs`, `service/owner_directory/lookup.rs`, and `crates/platform/auth/rox_auth/src/middleware/decode_jwt.rs` read paths; tests in `service/account_state.rs` and `api/account_cabinet.rs`.
- **Approach:** Add contract records/links for desired resources (including quota), contract version, and receipts while keeping `accounts.status` and `access_generation` as the lifecycle source; transition history reuses `account_lifecycle_audit` through an adapter, not a new parallel ledger. Map existing lifecycle, provisioning, entitlement, and owner data through adapters; expose the public resource states including `unconfigured` as a state with reason, plus freshness. Expose one read API returning desired, observed, reason, affected area, and confirmation source. Do not create a second status column or a second audit trail.
- **Patterns:** Existing `accounts` generation gate, `domain_outbox`, `provisioning_operations`, `owner_commands`/`owner_change_receipts`, and account cabinet read model.
- **Test scenarios:** An account with no provisioning row reads as unknown, not ready or zero; a closed/suspended account exposes that status and reason without leaking secrets; an account with mixed ready/pending resources keeps aggregate activity independent; a repeated transition with the same operation id returns the original outcome and one audit entry; a corrupt/unknown mapping is surfaced as unknown with affected area; a quota receipt absent from Core reads as unknown, not ready.
- **Verification:** `cargo test -p authentication_service service::account_state`; `cargo test -p authentication_service api::account_cabinet`; update `.sqlx` via the repository's `cargo sqlx prepare` workflow if `sqlx::query!` macros change. Record and rehearse migration backup/rollback and read-model recovery on representative data before enabling gates.

### U2. Legacy identity backfill and fail-closed classification

- **Goal:** Bring every existing human profile and agent into the immutable account contract before any gate relies on linked identity.
- **Requirements:** R4, R21; supports AE8; foundation for R6.
- **Dependencies:** U1.
- **Files:** New `services/authentication_service/src/service/account_state/backfill.rs`; a one-shot command/worker entry in `services/authentication_service/src/server.rs`; adjustments to `crates/rox_db/rox_db_client/src/user/create_user.rs`; an operator-visible report/read path in owner API or read model; tests in the backfill module and `local_e2e`.
- **Approach:** Walk existing profiles and agents, create missing immutable accounts (agents linked to owner/payer), set desired resource sets, and mark observations with unavailable source as unknown. Record unlinked identities and unresolved links without guessing; unlinked identities stay denied on gated surfaces with a visible reason and no access allowlist, and the owner links them through the normal repair path. Classify existing active/pending SSO or alternate-passkey accounts lacking Passkey or provisioning for U3's next-login checkpoint without changing their status here. Make the pass repeatable, paginated, and resumable.
- **Patterns:** Existing migration/backfill conventions in `crates/rox_db/rox_db_client/migrations/` and local DB tests using `connect_test_db`.
- **Test scenarios:** Existing human profile gets one linked account and remains idempotent on rerun; existing agent gets an account and payer link; profile with ambiguous identity is reported unlinked, not linked by email guess; existing SSO/alternate-passkey account missing Passkey or provisioning is classified for U3 remediation; rerun after partial failure creates no duplicates; source tables absent produce unknown counts rather than zero-ready; unlinked identity has no allowlist path and receives a denial reason.
- **Verification:** `cargo test -p authentication_service service::account_state::backfill`; `cargo test -p local_e2e --test rox_owner_admin` with the local DB environment; run the backfill dry-run report and compare counts against source tables; rehearse rerunning the backfill and restoring the pre-backfill snapshot.

### PR2: Rox activation, truthful visibility, and safe failures

Waits on: PR1 merged and deployed, and the identity backfill complete. Enabling the fail-closed session/key gate requires the backfill report to show no unexpected unlinked active identities.

### U3. Activation gate and entry-path convergence

- **Goal:** Make every entry path reach one activation transaction with persisted checkpoints, and deny working access until activation completes.
- **Requirements:** R2, R4, R6–R9, R22; implements F1; covers AE1, AE2.
- **Dependencies:** U1, U2.
- **Files:** `services/authentication_service/src/service/activation.rs`; `api/login/passkey.rs`; `api/registration/complete.rs`; `api/login/sso.rs`; `api/oauth/oauth_redirect.rs`; `api/oauth/passwordless_callback.rs`; `api/webhooks/user/create_user_webhook.rs`; `crates/rox_db/rox_db_client/src/user/create_user.rs`; `api/user/agent_setup.rs`; `service/owner_directory/invitations.rs`; `api/context.rs`; `api/jwt/refresh.rs`; `crates/platform/auth/rox_auth/src/middleware/decode_jwt.rs`; activation/pending web UI under `apps/web/src/features/`.
- **Approach:** Extract one activation service invoked by OTP+Passkey, SSO, invitations, and agents. SSO records email confirmation and enters a checkpoint needing Passkey; invalid/taken handle persists a blocked reason and next step instead of rolling into partial active. Remove the alternate passkey shortcut; make completion callable for pending and active-with-missing-obligations using the same operation ids. A pending-only enrollment capability is bound to account id plus verified IdP identity, limited to Passkey registration and handle selection, single-use and expiring, and never accepted by API, refresh, or owner routes. Route existing SSO/alternate-passkey accounts through a persisted Passkey checkpoint at next authentication, preserving resources and enqueuing missing required provisioning once. Move invitation acceptance inside completion after the account is active. Bind new agents to their own account/payer and resource set. Make session, refresh, API-key, and owner access accept only the current active generation; pending, unknown, unlinked, and stale-generation credentials fail closed with a visible reason. Define checkpoint screens for SSO awaiting Passkey, missing/invalid/taken handle, invitation not yet accepted, and denied pending/suspended/closed login: each names what remains, the primary action, resume route, and matching owner status; use existing locale files with Russian copy, non-color-only status indicators, focus placement after handle errors, live-region announcements, and narrow-screen stacking.
- **Execution note:** Add characterization tests for the current pending-SSO session path and alternate passkey path before removing or tightening them.
- **Patterns:** Existing idempotent `complete_registration_in_tx`, `enqueue_operation_in_tx`, invitation acceptance transaction, and generation checks.
- **Test scenarios:** SSO login creates a pending account with a Passkey checkpoint, issues no working session, and runs no inbox provisioning; completing Passkey activation creates handle, profile, storage, invitation acceptance, and exactly one set of resource operations; invalid handle stays visible blocked, then handle picker resumes and completes once; another account, a replayed checkpoint, or an expired checkpoint cannot complete activation; alternate passkey path can no longer set active without outbox/operations; existing SSO/alternate-passkey accounts route to Passkey on next login and missing provisioning runs once; pending/unknown/unlinked session and key requests are denied with reason; closed/suspended SSO login receives no session; agent signup creates an account under its payer and can be suspended/closed; replaying activation does not duplicate operations or invitations; each checkpoint state renders its required action and passes keyboard/screen-reader checks.
- **Verification:** `cargo test -p authentication_service service::activation`; `cargo test -p authentication_service api::login::passkey`; `cargo test -p authentication_service api::oauth`; `cargo test -p authentication_service service::owner_directory::invitations`; `cargo test -p authentication_service api::context`; `cargo test -p authentication_service api::jwt::refresh`; web tests for pending/handle-picker/checkpoint states plus `bun run check` in `apps/web`. Record the gate-off emergency path and rehearse that disabling the gate leaves backfill data intact.

### U4. Truthful resource and credential visibility

- **Goal:** Stop exposing or claiming an internal default key or unverified resource as ready, and show users/owners the observed state and reason.
- **Requirements:** R3, R4, R5, R15, R17, R18, R24; supports F3; covers AE5, AE6.
- **Dependencies:** U1.
- **Files:** `services/authentication_service/src/service/inference_keys.rs`; `api/inference_keys.rs`; `service/provisioning.rs`; `api/account_cabinet.rs`; `service/owner_directory/lookup.rs`; `apps/web/src/features/settings/rox-account/{InferenceKeys.tsx,Overview.tsx,api.ts,types.ts}`; `apps/web/src/features/owner-admin/{Keys.tsx,Directory.tsx}`.
- **Approach:** Filter slot `default` from every user list and reject claim, reveal, rotate, update, and delete with a uniform nonexistent/forbidden response that does not reveal existence; keep owner/server access separate. Translate provisioning state, quota receipt, flags, and receipts into the public state vocabulary, including `unconfigured` as a state; map `processing` honestly; remove synthetic ready for required resources and show optional resources separately. Use one presentation matrix for every public state in cabinet and owner views: Russian label, concise reason format, next action/affordance (wait, retry, contact owner, none), owner detail, and an existing locale key — never a raw enum token. Persist failure/unknown reason and freshness for user and owner views. Keep late-key revoke failures as unknown/open risk instead of persisting `revoked` locally. Apply non-color-only status indicators, live-region status updates, focus placement after actions, and narrow-screen stacking for long Russian copy.
- **Patterns:** Existing account-scope query/epoch UI pattern, `InferenceKeyMetadata` mapping, provisioning state enum, owner read model.
- **Test scenarios:** User key list never contains a default-slot key; direct claim/rotate/update/delete by default key id returns the same generic denial as an unknown id; external user keys remain visible and manageable; Core unconfigured shows `unconfigured` with reason and no ready key; quota without Core confirmation shows unknown/quota state, not ready; disabled provisioning worker shows blocked/unconfigured rather than pending forever; drive/starter synthetic slots do not appear ready; late revoke failure remains unknown and is visible to owner; user UI shows reason, not zero/empty, when source is unknown; every public state renders its label and next action in both user and owner views, with keyboard and screen-reader checks.
- **Verification:** `cargo test -p authentication_service service::inference_keys`; `cargo test -p authentication_service api::inference_keys`; `cargo test -p authentication_service service::provisioning`; targeted web tests for `settings/rox-account` and `owner-admin` plus `bun run check`; visual/responsive check at desktop and narrow widths.

### PR3: Core managed entitlement and operation contract

Waits on: parent owner-admin plan Core PR3 and PR4-core merged into `main`. Core deployment is required before PR4 Rox delivery uses the new contract.

### U11. Core managed entitlement and operation contract

- **Goal:** Give the runtime one atomic, effective-dated account entitlement command and reliable receipt/read-back for policy, key state, and operation outcomes.
- **Requirements:** R10–R14, R16, R19, R22, R23; implements F2/F4; covers AE3, AE4, AE7.
- **Dependencies:** Parent Core PR3/PR4-core merged into `main`.
- **Files:** `packages/core/src/rox-api.ts`; `rox-managed.ts`; `keys.ts`; `store.ts`; `types.ts`; `managed-inference.ts`; `settlement.ts`; `quota-buckets.ts`; new migration under Core migrations; `packages/core/test/{rox-managed,managed-inference,rox-inference-resolve,quota-buckets,quota-clock,migrations}.test.ts`.
- **Approach:** Extend the managed contract with one atomic entitlement command that writes account controls and channel policy under a single monotonic account version and `effectiveAt`, returning one receipt with component results. Store effective-dated policy history and select the applicable version at request time; scheduled narrowing applies without a later call, expansion is visible as confirmed only after receipt. Apply account deny/pause to managed internal and external admission; validate internal signed funding against the effective account budget and limits. Add operation-id lookup returning the original receipt/key state, expose key suspend/resume status, and classify a presented legacy key fingerprint as account/cohort metadata without granting managed rights (for U12/U13). Keep legacy unmarked keys outside managed admission, keep conflicting-fingerprint replay a 409, and keep same-operation replay idempotent.
- **Patterns:** Existing `parseRoxCommand`/`commandFingerprint`, `applyRoxCommand` transaction, `roxKeyReceipt`, managed admission reserve/dispatch/settle, and SQLite migration tests.
- **Test scenarios:** Same operation id and fingerprint returns one receipt and no duplicate policy/key; same id with different fingerprint returns 409; version must advance monotonically; future `effectiveAt` is accepted, not applied early, and applies exactly at its boundary; immediate account deny blocks both internal and external managed calls; suspension pauses new issuance and blocks spend; internal signed funding above the effective budget or rate is denied even when the caller signs a larger number; operation lookup returns the original key/policy/revocation receipt; legacy key classification returns cohort metadata without granting managed access; account and channel policy cannot diverge because one command writes both in one transaction; migration upgrades a representative pre-contract database without losing keys or policies.
- **Verification:** `cd packages/core && npx vitest run test/rox-managed.test.ts test/managed-inference.test.ts test/rox-inference-resolve.test.ts test/quota-buckets.test.ts test/quota-clock.test.ts test/migrations.test.ts`; `cd packages/core && npm run typecheck`; run the repository migration rehearsal script against a representative schema. Record and rehearse migration rollback/backup and operation-replay recovery before enabling the new contract version.

### PR4: Rox effective entitlement, owner lifecycle, and managed delivery

Waits on: PR2 merged and deployed; Core PR3 merged and deployed; parent gateway PR4 merged and deployed; parent owner-admin plan committed to `origin/main` with R31–R35 precedence available (or those rules inlined here). Enabling owner key actions and entitlement enforcement requires the Core contract deployment to be live.

### U5. Effective entitlement authority

- **Goal:** Compute one effective entitlement result from all bases and make every Rox surface and runtime decision use it.
- **Requirements:** R10–R12, R14, R25; implements F2; covers AE3, AE4, AE9.
- **Dependencies:** U1.
- **Files:** New migration/function under `crates/rox_db/rox_db_client/migrations/`; new `services/authentication_service/src/service/account_entitlement.rs`; `service/owner_policy/{engine,projection,model,windows}.rs`; readers in `api/account_cabinet.rs`, `service/owner_directory.rs`, `service/owner_directory/lookup.rs`, `service/owner_policy/impact.rs`; `crates/billing/ai_billing/outbound/src/{entitlement,composition}.rs`; `crates/billing/ai_billing/core/src/{admission,models}.rs`; `crates/ai/sessions/agent_inmem/core/src/model_access.rs`; `crates/comms/ai_chat/core/src/models/model_access.rs`; `crates/comms/ai_chat/inbound/src/http/extractors.rs`; legacy quota route `services/authentication_service/src/api/user/get_user_quota.rs` and `api/user.rs`; tests alongside these modules.
- **Approach:** Replace the tier-only SQL projection and roles-only runtime derivation with one account/instant result including tariff/tier, channels, models/routes/providers, limits/windows, version, and effective time; an agent derives this from its linked payer account within its resource scope. Evaluate published policy through the parent engine using R31–R35 precedence; published baseline profiles are explicit inputs; no matching rule yields a deny with reason. Cache by contract version and effective instant, revalidate freshness at admission via bounded TTL/authoritative version check, fail closed if freshness is unprovable, and invalidate across replicas on publish/rollback and assignment change. Policy publish/rollback transactionally enqueues resolved entitlement delivery for every matched account at the new version ahead of its effective time. Migrate cabinet, owner, billing admission, model access, and key provisioning to this result; remove the old independent derivations. Make the legacy quota route contract-derived or explicitly non-authoritative so it cannot grant access.
- **Patterns:** Parent owner-policy compile/project/simulate path; existing manual-assignment window logic; sanitized admission errors.
- **Test scenarios:** Manual owner assignment changes the same tier and model decision in cabinet, owner, billing admission, and model access while roles and payment stay unchanged; published policy model rule drives allowed models and unmatched account gets deny with reason; future assignment/policy start and end act at the exact boundary; role/seat change cannot leak a broader tier after a manual downgrade; publish/rollback invalidates cached result and enqueues all matched accounts; dropped invalidation or crossed boundary serves deny, not stale broader rights; agent entitlement derives from payer and denies when payer loses the basis; legacy quota request cannot grant access from snapshot data; missing policy data yields deny, not a hardcoded free model.
- **Verification:** `cargo test -p authentication_service account_entitlement`; `cargo test -p ai_billing_core`; `cargo test -p ai_billing_outbound`; `cargo test -p agent_inmem_core`; `cargo test -p ai_chat_core`; `cargo test -p authentication_service api::account_cabinet`; `cargo test -p authentication_service service::owner_policy`; `cargo test -p authentication_service api::user`. Record the flag-off/kill-switch and rollback path for the new entitlement function and verify old readers do not silently re-derive.

### U6. Owner lifecycle and key commands with durable receipts

- **Goal:** Let the owner suspend, resume, close, restore, and manage keys with idempotent commands and per-component confirmation.
- **Requirements:** R2, R20, R22, R23; implements F4; covers AE7.
- **Dependencies:** U1, U3, U5, U7.
- **Files:** `services/authentication_service/src/api/owner.rs`; new `service/account_state/owner_commands.rs` or `service/owner_lifecycle.rs`; `service/account_lifecycle.rs`; `service/owner_change.rs`; new migration for component receipts/outbox links; `apps/web/src/features/owner-admin/{Directory.tsx,Keys.tsx,OwnerAdmin.tsx,client.ts}`; tests in `api/owner/test.rs`, `service/account_lifecycle.rs`, and owner web tests.
- **Approach:** Extend the signed preview/execute contract with lifecycle and key domains. Execute performs the local generation transition and writes the durable command plus outbox components in one transaction; external Core writes (policy, key issue/rotation/revocation) run through U7 and record pending/confirmed/unknown per component. Gateway admission has no separate write receipt: its effect is derived from Core's effective version and verified at request time. Suspend/close block locally immediately and are shown as executed only after Core confirms account deny; a bounded deadline keeps them pending and exposes an owner emergency key revocation, while managed-only admission fails closed if Core is unreachable. Resume restores the account pause only after clearance. Payer suspend/close cascades to linked agent accounts and revokes their Core funding. Close enqueues key/key-suspended/consent/schedule revocation and blocks resource operations; restore uses stored prior stage within the window, keeps passkeys for fresh authentication, reissues the default key as a new generation if active and entitled, and never revives revoked keys or consents. Key actions call managed suspend/resume/rotate/revoke commands; unsupported Core/key states show as pending, not success. Owner UI defines command-in-flight, per-component pending/confirmed/unknown rows, refresh/retry actions, and no duplicate retry while pending; use live regions and narrow-screen stacking for long Russian labels.
- **Patterns:** Owner command preview/execute, `command_id`/`request_id` idempotency, WebAuthn assertion, `account_lifecycle` audit, owner CSRF header.
- **Test scenarios:** Suspend bumps generation and denies sessions immediately while Core pause is pending; command is not shown executed until Core deny confirms; delayed/failed deny hits the deadline and shows emergency state; resume does not revive a rotated/revoked key; close from pending restores to pending, not active; close from suspended restores suspended; close from active restores active with a new-generation default key and fresh auth; payer suspend/close cascades to linked agents and revokes their funding; closing during issuance leaves late key issuance neutrally blocked/revoked after confirmation; replay of suspend/close/restore returns the original receipt and one audit event; Core unavailable leaves component unknown and owner UI shows open risk; key suspend/resume/rotate/revoke are idempotent and visible per component; command/receipt rows pass keyboard and screen-reader checks.
- **Verification:** `cargo test -p authentication_service api::owner`; `cargo test -p authentication_service service::account_lifecycle`; `cargo test -p local_e2e --test rox_owner_admin`; owner web tests plus `bun run check` in `apps/web`. Rehearse disabling the new command domain and replaying a pending command without duplicate local or Core effects.

### U7. Rox Core client and managed entitlement/key delivery

- **Goal:** Deliver all desired entitlement, credential, and revocation changes to Core idempotently and expose confirmed versus pending state.
- **Requirements:** R13, R15–R18, R22, R23; implements F2/F3; covers AE5, AE7.
- **Dependencies:** U4, U5, U11.
- **Files:** `services/authentication_service/src/service/inference_keys.rs`; `service/provisioning.rs`; new delivery worker/module under `service/account_state/`; event handling in `server.rs`; `api/account_cabinet.rs` and owner read model for desired/confirmed; provisioner tests and Core client tests using `wiremock`.
- **Approach:** Extend `InferenceKeyBackend` and `OmniRouteCoreClient` for the managed entitlement, key issue/rotate/suspend/resume/revoke, snapshot, and operation-lookup calls with contract version, operation id, generation, effective time, and receipt parsing. Consume `account.entitlement.changed`, policy-publish/rollback fan-out, activation, lifecycle, and owner events from the outbox; compute and send resolved entitlement once per account/version, including all matched accounts of a policy publish ahead of its effective time. Issue the default key as a managed internal key with the activation operation id; derive limits/policy from effective entitlement and express explicit no local cap rather than null ambiguity. Reconcile timeouts by operation id and snapshot; never mark ready or revoked on an unconfirmed response. Show desired versus confirmed and reasons in account/owner reads, deriving gateway effect from the Core effective version rather than expecting a separate gateway write receipt.
- **Patterns:** Existing outbox/provisioning worker idempotency, operation id, `reconcile_by_operation_id`, unconfigured `retryable` state, Core mock tests.
- **Test scenarios:** Entitlement change creates one operation and confirmation; policy publish/rollback enqueues every matched account at the new version ahead of effective time; repeated event/worker run does not resend a duplicated operation; narrowing blocks locally and reaches Core with effective time; expansion remains pending until receipt; Core returns timeout/outcome unknown, reconcile by operation id resolves once without duplicate key; Core unavailable leaves unconfigured/retryable with visible reason, not ready; close/suspend during key issue leaves late key neutrally revoked after confirmation; default key limits equal the resolved entitlement or explicit no-local-cap, not ambiguity; gateway effect is shown from Core version and admission probe, never permanent unknown.
- **Verification:** `cargo test -p authentication_service service::inference_keys`; `cargo test -p authentication_service service::provisioning`; `cargo test -p authentication_service service::account_state`; `cargo test -p local_e2e --test rox_owner_admin` with local Core mock/stand. Rehearse replaying a pending delivery after Core outage and disabling the delivery worker without marking keys ready.

### U13. Legacy external key migration and cohort

- **Goal:** Remove the unmanaged-key bypass by inventorying every legacy key, upgrading only verifiably owned keys, and revoking/reissuing the rest behind an owner-visible cutoff.
- **Requirements:** R16, R19, R21, R22, R23; covers AE7, AE8; supports KTD9.
- **Dependencies:** U7, U11.
- **Files:** New `services/authentication_service/src/service/account_state/legacy_keys.rs`; reuse `service/inference_keys.rs` and `service/provisioning.rs`; owner inventory/preview/execute read model in `api/owner.rs`; `apps/web/src/features/owner-admin/Keys.tsx`; Core classification contract from U11; tests in the new module, `local_e2e`, and Core `rox-binding-upgrade.test.ts`.
- **Approach:** Inventory legacy unmanaged Core/gateway keys and classify each by account and cohort through Core without granting managed rights. Upgrade a key to managed external only with an operator-verified fingerprint-to-account-and-purpose binding; shared, deployment, ambiguous, or unverified keys are refused upgrade and revoked/reissued with a new managed key and operation id. Record binding and refused-upgrade audit; owner preview lists affected accounts, shared-key exposure, and replacement impact; repeated migration is idempotent and never reveals a secret. Mark migrated accounts/keys with a cohort marker for U12; cutoff leaves zero unmanaged keys in that cohort.
- **Patterns:** Existing binding-upgrade path, owner preview/execute confirmation, operation-id idempotency, key-prefix/last4 non-secret metadata.
- **Test scenarios:** Verified key upgrades once and old secret stops working; shared deployment key or ambiguous/unverified key is refused and revoked/reissued, never bound to one account; owner preview shows owner, type, and replacement impact; replaying migration creates no duplicate key or audit record; a cohort with all keys migrated reports zero unmanaged keys; unmanaged keys outside the cohort remain visible and reported.
- **Verification:** `cargo test -p authentication_service service::account_state::legacy_keys`; `cargo test -p authentication_service service::inference_keys`; `cargo test -p local_e2e --test rox_owner_admin`; Core `npm test -w @omniroute-ops/core -- test/rox-binding-upgrade.test.ts`; rehearse migration preview, rollback of a failed replacement, and repeat run.

### PR5: Gateway managed-only admission

Waits on: parent gateway PR4 merged into `main`; Core PR3 deployed; PR4 merged and deployed with U13 cohort migration complete. U12 ships with the managed-only cohort switch off; the switch is enabled with U8 for the same cohort.

### U12. Gateway managed-only admission and signed internal context

- **Goal:** Make the gateway enforce the account contract for all Rox traffic and remove unmanaged-key and shared-key bypasses.
- **Requirements:** R13, R19, R22, R23; implements F2/F3; covers AE7.
- **Dependencies:** Parent gateway PR4 merged, U11, U13.
- **Files:** `src/sse/services/roxAdmission.ts`; `src/sse/services/roxAdmission/{protocol,core,receipts}.ts`; `src/sse/services/roxIdentity.ts`; `src/proxy.ts`; `src/server/authz/pipeline.ts`; `src/sse/services/auth.ts`; `src/app/api/v1/ws/route.ts`; `src/lib/ws/handshake.ts`; `tests/unit/{rox-admission,rox-identity,rox-transport,rox-stream-end,rox-cors,rox-receipt-autorestore,rox-receipt-boot-drain,json-portable-managed-keys}.test.ts` and new effective-policy/account-deny tests.
- **Approach:** Rebase/complete parent PR4 admission and add a cohort-scoped managed-only mode for Rox inference: Core classifies a presented key/account as managed, migrated-cohort legacy, or non-cohort before admission (by key fingerprint or signed internal context), without granting managed rights. When enabled for a cohort, a request from a migrated cohort requires a managed external key or valid signed internal context; unmarked cohort legacy keys are denied before provider dispatch with a safe reason, while non-cohort traffic is unchanged. Pass account deny/pause, effective-dated policy, and quota decisions from Core through to the client; Core unavailable fails closed for managed/cohort requests. The switch stays off until U8 enables the same cohort's signed built-in path. Keep signed internal headers strict and reject mixed credentials/WS bypasses. Ensure BYOK paths outside Rox gateway are not classified as Rox traffic.
- **Patterns:** Existing `identifyRoxCaller`, HMAC canonicalization, Core resolve/reserve/dispatch/settle, durable receipts, managed key DB marker.
- **Test scenarios:** A migrated-cohort legacy key is denied before provider send; a non-cohort legacy key remains unchanged; managed external key gets deny when account is paused/closed or policy time starts; internal signed context with valid account/generation reaches Core and provider; expired/oversized/wrong-signature context is denied; Core unavailable returns 503/fail closed for managed/cohort requests, not legacy bypass; shared deployment key is denied after cohort cutoff; WS/legacy path cannot carry managed credentials; managed external flow still settles once and durable receipts survive restart.
- **Verification:** Targeted gateway harness from the package script: `DISABLE_SQLITE_AUTO_BACKUP=true node --max-old-space-size=8192 --import tsx/esm --import ./open-sse/utils/setupPolyfill.ts --import ./tests/_setup/isolateDataDir.ts --test --test-force-exit tests/unit/rox-admission.test.ts tests/unit/rox-identity.test.ts tests/unit/rox-transport.test.ts tests/unit/rox-stream-end.test.ts tests/unit/rox-cors.test.ts tests/unit/rox-receipt-autorestore.test.ts tests/unit/rox-receipt-boot-drain.test.ts tests/unit/json-portable-managed-keys.test.ts`; `npm run test:migrations:fresh`; `npm run typecheck:core`; `npm run build`. Rehearse turning the cohort switch off and confirm no shared-key fallback is introduced.

### PR6: Built-in AI account-bound cutover

Waits on: PR4 (including U13) and PR5 merged and deployed with the cohort switch off; default internal key and policy confirmed for cohort accounts. Enable U8 and the U12 cohort gate together only after that confirmation; the switch must never turn on before the signed built-in path for the same cohort.

### U8. Built-in AI server-side signer and cohort cutover

- **Goal:** Make built-in AI use the account's managed internal key and signed context, removing shared deployment-key bypass with an explicit unavailable state.
- **Requirements:** R18, R19; implements F2/F3; covers AE5, AE7.
- **Dependencies:** U7, U12.
- **Files:** `services/agent_harness_service/src/anthropic_gateway.rs`; `services/agent_harness_service/src/{config.rs,lib.rs}`; `crates/ai/primitives/agent_loop/src/{model/router.rs,agent_loop.rs}`; `crates/ai/sessions/agent_inmem/inbound/src/rig_engine.rs`; new server-side signer module in Rox auth/agent service; built-in AI web surface under `apps/web/src/features/chat/` and `apps/web/src/features/agent-conversations/components/`; provider/agent and web tests.
- **Approach:** Add a server-only context signer that, from the authenticated account/initiator request context, resolves the managed internal key id and effective entitlement, builds the short-TTL signed context (issuer, account, initiator, profile, expiry, funding, job/consent when present), includes a signing key id, and signs the canonical request plus idempotency key. Route built-in model calls and Anthropic gateway calls through this signer and send the signed headers; remove `ROX_API_KEY` fallback from the built-in path. Keep BYOK/`with_provider_api_key` as a separate channel with no Rox balance. Enable the U8 cohort and U12 cohort gate together after key/policy confirmation; if key/policy is not confirmed, render explicit «ИИ пока недоступен» in the built-in AI surface with reason and next step, disable send or return an inline block, and never use a shared key.
- **Patterns:** Existing `without_shared_fallback` and `with_provider_api_key` seams, gateway internal headers/protocol, admission error mapping.
- **Test scenarios:** Built-in request carries signed internal key/context and Core usage is attributed to the account; account without confirmed key renders «ИИ пока недоступен» with reason/next step, makes no provider call, and exposes the account status link; shared `ROX_API_KEY` is never used when the flag is on; BYOK request remains on its own channel and does not affect Rox balance; expired/invalid signer context is denied; U8 and U12 cohort switch moves together and skips unready accounts; close/suspend during a call prevents further dispatch through Core admission.
- **Verification:** `cargo test -p agent_harness_service`; `cargo test -p agent_loop`; `cargo test -p agent_inmem_inbound` (if the package exposes these tests) or `cargo test -p agent_inmem`; `cargo test -p authentication_service`; targeted web tests for the unavailable state plus `bun run check`; staging cohort check with actual gateway/Core. Rehearse disabling the cohort flag; it must stop dispatch with explicit unavailable, never restore shared-key traffic.

### PR7: Declarative desired/observed reconciliation

Waits on: PR6 merged and deployed; Core PR3 and gateway PR5 deployed.

### U9. Reconciliation, discrepancy explanation, and safe repair

- **Goal:** Continuously compare desired contract state with observed lifecycle, entitlement, policy, key, and resource state across all accounts and offer previewed idempotent repair.
- **Requirements:** R4, R5, R20–R24; implements F4; covers AE8.
- **Dependencies:** U4, U5, U6, U7.
- **Files:** New `services/authentication_service/src/service/account_state/reconciliation.rs` (and worker/module); reuse reconcile/repair/retry helpers in `service/provisioning.rs`; owner read/preview/execute commands in `api/owner.rs`; worker spawn in `server.rs`; `apps/web/src/features/owner-admin/{Directory.tsx,Keys.tsx}`; `crates/testing/local_e2e/tests/rox_owner_admin.rs`.
- **Approach:** Scan all accounts, including pending/suspended/closed and unlinked legacy records, comparing desired resources/entitlement/version with local observations and Core managed snapshot/operation lookup. Keep scan errors and unavailable sources as unknown, separate from discrepancies; never clear a discrepancy because a read failed. Present scope/counts and consequences to the owner; repair only after explicit confirmation, reusing existing operation ids and refusing revoked/ambiguous links. Paginate/rate-limit the scan and repairs, and close a discrepancy only on a confirming receipt. Owner UI defines running, partial-source-unknown, complete-empty, no-discrepancies, retry and per-component result states; refresh/polling shows progress and disables duplicate retry while pending; status updates use live regions, non-color-only indicators, and narrow-screen stacking.
- **Patterns:** Existing `reconcile_inference_key_provisioning`, `repair_missed_key_issuance`, `admin_retry_unknown_operation`, signed owner preview/execute, wiremock Core tests.
- **Test scenarios:** False-ready local key with no active Core key is reported and repaired with one confirmed key; duplicate/orphan keys and entitlement/policy divergence are classified with evidence; a scan error shows unknown and does not erase a prior known discrepancy; pending and suspended accounts are included; repair refuses revoked/ambiguous links without side effects; repeated repair and rerun produce no duplicate keys; a closed discrepancy reopens if the next scan observes a divergence; owner UI renders running, partial-source-unknown, complete-empty, and per-component states, disables duplicate retries, and shows scope, reason, affected area, and risk without SSH; keyboard and screen-reader checks pass.
- **Verification:** `cargo test -p authentication_service service::account_state::reconciliation`; `cargo test -p authentication_service service::provisioning`; `cargo test -p local_e2e --test rox_owner_admin`; targeted owner web tests plus `bun run check` in `apps/web`. Rehearse stopping the reconciliation worker mid-scan and resuming without duplicate repairs.

### PR8: Documentation and legacy source retirement

Waits on: PR6 and PR7 merged and deployed.

### U10. Documentation, legacy quota retirement, and cleanup

- **Goal:** Remove contradictory legacy decision paths from operation and make active docs match actual flags, commands, and contract surfaces.
- **Requirements:** R25; covers AE9.
- **Dependencies:** U3, U5, U7, U8, U9.
- **Files:** `docs/runbooks/rox-owner-admin.md`; `docs/rox-account/as-is.md`; `docs/guides/production-rox-one.md`; `docs/runbooks/ai-quota-enforcement.md`; relevant config/legacy flag references; cleanup checks for temporary flags/helpers.
- **Approach:** Replace stale SHA/migration claims and shared-key instructions with actual configuration, contract states, and verification commands. Document the legacy quota path as retired (U5 made it non-authoritative), keep legacy snapshot flags read-only, and describe real operational switches. Remove temporary compatibility flags, duplicate resolvers, debug helpers, and throwaway scripts after cutover, keeping only real operational flags. Document deployment prerequisites, rollback/kill switches, and staging checks from the Verification Contract.
- **Patterns:** Existing runbook format and route deprecation conventions; no new docs framework.
- **Test scenarios:** Documented flag names and values match the code; a runbook command succeeds against the described local setup; a removed temporary flag has no remaining code path; active docs no longer claim the shared deployment key is the built-in path; each runbook states the gate-off/rollback command and verification step.
- **Verification:** run each documented verification command on the target environment; search docs for old SHAs, old migration assumptions, and `ROX_API_KEY` built-in claims and confirm each remaining mention is historical or BYOK-specific; grep for removed temporary flags/helpers and confirm no remaining code path.

---

## Verification Contract

Run the repo-scoped checks below for every change in the unit's files, plus the edge-case scenarios named by the unit. A green unit check does not replace the staging checks at the end.

| Area | Commands | What it proves |
|---|---|---|
| Rox Rust | `cargo test -p authentication_service`; `cargo test -p ai_billing_core -p ai_billing_outbound -p agent_inmem_core -p ai_chat_core -p agent_loop`; `cargo test -p agent_harness_service`; `cargo fmt --all -- --check` | Contract transitions, activation, key/resource state, entitlement, delivery, billing/model access, gateway client and signer behavior |
| Rox DB integration | `cargo test -p local_e2e --test rox_owner_admin` with `LOCAL_E2E_DATABASE_URL`, `LOCAL_E2E_AUTHENTICATION_URL`, `LOCAL_E2E_OWNER_CORE_URL`, `LOCAL_E2E_OWNER_GATEWAY_URL`, `LOCAL_E2E_OWNER_FUSIONAUTH_URL` as applicable | DB-real activation, owner commands, reconciliation, and end-to-end Rox flows on a disposable stack |
| Rox web | `cd apps/web && bunx vitest run --fsModuleCache src/features/owner-admin src/features/settings/rox-account src/features/chat src/features/agent-conversations`; `cd apps/web && bun run check` | Activation/checkpoint screens, user/owner read models, pending/unknown/confirmed states, built-in AI unavailable state, key visibility, command confirmation UI, type and lint checks |
| Core | `cd packages/core && npx vitest run test/rox-managed.test.ts test/managed-inference.test.ts test/rox-inference-resolve.test.ts test/quota-buckets.test.ts test/quota-clock.test.ts test/migrations.test.ts` plus new effective-policy/operation tests; `cd packages/core && npm run typecheck`; migration rehearsal script against a representative pre-contract SQLite schema | Atomic entitlement versioning, effective-time selection, account deny/pause, internal funding validation, operation receipts, replay/conflict, migration safety |
| Gateway | Targeted gateway harness over `rox-admission`, `rox-identity`, `rox-transport`, `rox-stream-end`, `rox-cors`, `rox-receipt-autorestore`, `rox-receipt-boot-drain`, `json-portable-managed-keys` (see U12); `npm run test:migrations:fresh`; `npm run typecheck:core`; `npm run build` | Managed-only admission, signed internal context, account deny/pause propagation, fail-closed Core outage, durable receipts, WS/legacy rejection |
| Cross-service staging | Real Rox, Core, gateway, and provider-configured staging; configure and verify `ROX_OMNIROUTE_CORE_URL`, `ROX_OMNIROUTE_CORE_TOKEN`, `ROX_CORE_URL`, `ROX_INFERENCE_TOKEN`, `ROX_CONTEXT_HMAC_SECRET`, `ROX_FLAG_RESOURCE_PROVISIONING`, `ROX_FLAG_INFERENCE_KEY_ISSUANCE`, owner bindings, and cohort-scoped managed-only mode before enabling | End-to-end behavior not provable by local unit tests: SSO/pending denial, activation/provisioning, manual assignment in runtime, closure/suspension cut-off, legacy-key cohort cutoff, built-in AI attribution, reconciliation repair |

### Staging scenario matrix

These checks are required before the related flag or cohort is enabled. Record the environment, artifact revision, configuration digests, commands, observations, and screenshots where applicable.

1. **Pending and SSO:** a new SSO account has no working session and no inbox/provisioning side effect until Passkey and handle complete; pending-only enrollment rejects another account, replay, or expired checkpoint; the same checkpoint/pending reason appears in user and owner views.
2. **Activation replay:** interrupt activation after account creation or provisioning enqueue; repeat login and completion; exactly one account, one activation event, and one operation per required resource result; existing SSO/alternate-passkey accounts route to Passkey remediation once.
3. **Manual entitlement:** assign and revoke a manual owner plan while role/seat data is unchanged; cabinet, owner view, AI admission, and key limits agree, including a future start/end boundary; an agent inherits payer basis and loses it on payer suspend/close.
4. **Policy and baseline:** publish a model/access policy and a baseline profile; every matched account is enqueued ahead of the effective boundary, a matched account gets the policy result, an unmatched account is denied with reason, and a rollback invalidates stale cache across replicas.
5. **Core outage and timeout:** stop Core or inject a timeout during key issue, entitlement delivery, and revocation; UI shows unconfigured/retrying/unknown, no key is ready, retry by operation id produces no duplicate, and late success after close/suspend grants no access; delayed owner deny hits the deadline and shows emergency state.
6. **Owner lifecycle and key actions:** suspend/resume/close/restore and key suspend/rotate/revoke from the owner console; local access stops immediately, Core components show pending/confirmed/unknown, gateway effect follows the Core version, restore returns the prior stage (including suspended), and revoked keys/consents stay revoked.
7. **Legacy and reconciliation:** run the backfill report, migrate only operator-verified key bindings, revoke/reissue shared/deployment/ambiguous/unverified keys, verify the cutoff denies unlinked identity with reason and no allowlist, then run a discrepancy scan/repair and confirm no duplicates and no false-ready key.
8. **Built-in AI and BYOK:** enable U8 and U12 for the same cohort after key/policy confirmation; built-in AI calls carry account context and appear in Core usage; an unready account renders «ИИ пока недоступен» with reason and no provider call; shared-key fallback is absent; a BYOK call stays on its own channel without Rox balance impact.
9. **Browser/visual check:** open activation/pending/handle-picker screens, user InferenceKeys/Overview, built-in AI unavailable state, and owner Directory/Keys in a real browser at desktop and narrow widths; check pending/blocked/unknown/ready reasons, desired versus confirmed, loading/error states, keyboard focus, live-region announcements, screen-reader labels, and that no secret or internal default key is rendered.
10. **Rollback and recovery:** disable any new gate/cohort switch, restore or roll back the contract migration on representative data, replay the backfill and key migration, and verify no duplicate account/key/operation and no silent return to shared-key traffic; record the recovery command and observed result.

### Verification limits

- Local unit tests use isolated SQLite/mocks and cannot prove real provider dispatch, deployed flags/tokens, gateway replicas/cache purge, or production data quality. Those require the staging matrix.
- The Rox working checkout is on a different branch from `origin/main`; implementation and verification must run from a worktree based on the stated baselines.
- If any command above is unavailable on the execution host, record the missing tool/env and run the closest authorized equivalent; a skipped check is not a pass and the related unit is not done.

---

## Definition of Done

- Every requirement R1–R26 is implemented and traceable to a unit, test scenario, or deployment check; every acceptance example AE1–AE9 and flow F1–F4 has observed evidence, not only code.
- One authoritative contract exists: stage, generation, desired/observed resources (including quota), effective entitlement (including tariff/tier), and transition history are read from the contract service; no surface or runtime re-derives a competing tier, model list, or resource status.
- All entry paths converge on one activation gate; pending-only enrollment is identity-bound and expiring; pending, unknown, unlinked, suspended, and closed credentials are denied with a visible reason; invitation or agent paths cannot create half-active accounts; existing SSO/alternate-passkey accounts route to remediation.
- Resources are ready only on owning-system confirmation; synthetic ready is gone from required resources; `unconfigured` is an explicit state; internal default keys are never listed or revealed to users/owners; built-in AI uses account-bound signed context and never silently uses shared `ROX_API_KEY`; BYOK remains separate; the UI shows explicit AI unavailable with next step.
- Owner commands are idempotent and show desired/confirmed/pending/unknown results for Core components; gateway effect follows the Core version; suspend/close/resume/restore and key actions have audit, generation, and bounded-delivery rules; payer suspend/close cascades to agents; unknown risk is visible and never shown as success.
- Existing human and agent identities are backfilled; existing SSO/alternate-passkey gaps are classified; legacy keys migrate only with verified ownership, and shared/deployment/ambiguous keys are revoked/reissued; after cutoff unlinked identities fail closed with an explicit reason and no allowlist; reconciliation repairs only with confirmation and never duplicates or resurrects revoked material.
- Core/gateway contract changes are merged and deployed behind the stated gates; U12 ships with the cohort switch off; U8 and U12 enable the same cohort only after key/policy confirmation; staging scenario matrix evidence is attached.
- Migrations and backfills are rehearsed on representative data, repeatable, and safe to retry; rollback/kill-switch and recovery paths are recorded and exercised in every migration, cutover, and gate unit; no duplicate account, key, operation, or audit entry is produced on rerun.
- Active runbooks, production guide, as-is document, and quota guide match actual flags, commands, and contract behavior; legacy quota decisions are retired and documented as non-authoritative.
- Cleanup is complete: temporary compatibility flags, dual reads/writes, throwaway scripts, debug endpoints, dead helpers, and superseded policy resolvers are removed; only real operational switches remain.
- Verification evidence includes commands, exit codes, migration rehearsal results, test summaries, browser/screen-reader observations, rollback evidence, and staging results for the delivered revision. A unit or release with a missing check, unresolved unknown risk required for safety, or unverified external prerequisite is not done.
