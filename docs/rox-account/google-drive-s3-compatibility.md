# Отчёт совместимости: экспериментальный `google-drive-s3` (`77c2a06486`) vs серверный `GoogleDriveAdapter` (RX-10)

Дата подготовки: 2026-12-11  
Статус живого подключения к Google Drive: **`storage_capacity_verified=false` / `blocked_external`** (живой OAuth-токен с scope `drive.file`, верификация `about.get` / `permissionId` и фактическая свободная ёмкость целевого диска владельца `ROX_DRIVE_EXPECTED_OWNER` не подтверждались в контуре без внешних секретов).

---

## 1. Инженерный вердикт

**Прямая подмена `S3_ENDPOINT` на экспериментальный шлюз `google-drive-s3` (`77c2a06486`) ЗАПРЕЩЕНА.**

Вместо имитации S3 поверх Google Drive в Rox реализован переключаемый `StorageProvider` (`crates/documents/src/outbound/storage_provider.rs`) с прямым серверным адаптером `GoogleDriveAdapter` (Google Drive API v3, scope `drive.file`, конвертное AES-256-GCM шифрование с ключами вне Drive, детерминированная структура папок `Rox/<env>/(users|teams)/<uuid>`, resumable upload, двойная сверка `ciphertext_sha256` + `plaintext_sha256`, реестр `storage_object_providers` и учёт квот через `user_quota::storage_quota`).

### Три блокирующие причины запрета `S3_ENDPOINT -> google-drive-s3` (`77c2a06486`)

1. **Отсутствие проверки TTL подписанных URL (`verifySignature`):** в реализации `google-drive-s3` (`77c2a06486`) проверка подписи не валидирует истечение срока действия (`X-Amz-Expires` / `X-Amz-Date`). В Rox подписанные ссылки `PUT` (`crates/documents/src/outbound/s3_upload_url.rs`) выпускаются с TTL 120 секунд — перехваченная ссылка на `google-drive-s3` остаётся бессрочно валидной.
2. **Отсутствие верификации SHA-256 полезной нагрузки:** `s3_upload_url.rs` подписывает `PUT` с обязательным `x-amz-checksum-sha256` (`checksum_sha256(base64_encoded_sha)`), а `ReqwestDocumentBytesUploader` (`document_bytes_upload.rs`) передаёт этот заголовок для сквозной проверки целостности. `google-drive-s3` не проверяет `x-amz-checksum-sha256` / `x-amz-content-sha256`, что допускает тихую подмену или повреждение байтов в транзите.
3. **Недетерминированное разрешение коллизий имён в Google Drive:** Google Drive допускает несколько файлов с одинаковым `name` в одной папке. `google-drive-s3` при поиске ключа берёт первый попавшийся файл по имени (`files[0]`), что при гонках записи, ретраях или повторной загрузке приводит к чтению устаревшей версии, потере обновлений и непредсказуемому удалению.

Дополнительно: настройка `PUBLIC_READ_BUCKETS` в `google-drive-s3` **категорически запрещена** для Rox — ни один объект пользователя или Team не может иметь публичных ссылок Google Drive (`anyone`), а OAuth-токен владельца (`ROX_DRIVE_EXPECTED_OWNER`) никогда не покидает серверный контур.

---

## 2. Матрица совместимости по операциям и инвариантам

| Критерий | Требование Rox (S3 / `documents`) | Экспериментальный `google-drive-s3` (`77c2a06486`) | Серверный `GoogleDriveAdapter` (`crates/documents`) |
|---|---|---|---|
| **SigV4 аутентификация** | Полная SigV4 + короткоживущие presigned URLs | Неполная реализация SigV4, расхождения с `aws-sdk-s3` | Не требуется на стороне Drive: сервер вызывает Drive API v3 напрямую по OAuth Bearer-токену (`Zeroizing<String>`), клиенту токен не выдаётся |
| **TTL подписанных URL** | `s3_upload_url.rs`: строгий TTL 120 с | **НЕБЕЗОПАСНО:** `verifySignature` не проверяет истечение срока действия | Клиент работает только через серверный endpoint Rox + изолированный S3 staging (`_rox_tmp_staging/`), где действует нативный S3/Rox auth |
| **SHA-256 payload signing (`s3_upload_url.rs`)** | Обязательный `x-amz-checksum-sha256` | **НЕТ:** заголовок игнорируется, целостность не проверяется | **ДА:** раздельные `plaintext_sha256` и `ciphertext_sha256`; обязательная сверка на readback до фиксации указателя (`IntegrityMismatch` -> откат) |
| **`HEAD` объекта** | `head_object` (размер, MIME, существование) | Эмулируется поиском по имени (уязвимо к коллизиям) | **ДА:** `storage_object_providers` + `files.get(fileId, fields=...)` с проверкой ACL и `parent_folder_id` |
| **`GET Range`** | Частичное чтение (PDF viewer, медиа, потоки) | Ограниченно / несовместимо с клиентским шифрованием | **ДА:** аутентифицированная проверка AES-256-GCM + SHA-256, затем точный срез `[start..=end_inclusive]` (для S3 — нативный `Range: bytes=...`) |
| **Multipart / Resumable upload** | Надёжная загрузка крупных файлов и ретраи | Multipart S3 эмулируется неполно; разрыв теряет прогресс | **ДА:** нативный Google Drive Resumable Upload (`uploadType=resumable`, `Content-Range`, `308 Resume Incomplete`, опрос offset `bytes */total`), единый `upload_id` без двойного списания квоты |
| **Overwrite / версионирование** | Неизменяемые версии `(object_id, version_id)` | Перезапись по имени создаёт дубликаты в Drive | **ДА:** каждая версия имеет уникальный `external_file_id` (`fileId`) и первичный ключ `(object_id, version_id)` в `storage_object_providers` |
| **Delete / корзина (Trash)** | Мягкое удаление в корзину без мгновенного освобождения квоты; освобождение при `purge` | `DELETE` не согласован с `user_quota` и Drive Trash | **ДА:** `trash_object` (`trashed=true`, байты заняты), `restore_object` (`trashed=false`), `purge_object` (`files.delete` + освобождение `size_bytes + overhead` в `user_quota`) |
| **Изоляция бакетов / владельцев** | Жёсткое разделение `account` / `team` и запрет path escape | Плоские префиксы поверх одного Drive без криптоизоляции | **ДА:** отдельные папки `Rox/<env>/users/<account_uuid>` и `Rox/<env>/teams/<team_uuid>` + отдельные KEK на `(owner_kind, owner_id, key_id)` вне Drive + проверка `external_file_id` (`Forbidden` / `PathEscapeForbidden`) |
| **CORS (прямые браузерные загрузки)** | CORS на presigned URLs | Хрупкая прокси-настройка CORS поверх Drive | Браузер не обращается в Google Drive напрямую; CORS остаётся только на контуре Rox/S3 staging |
| **Надёжность `ObjectCreated` событий** | Финализация загрузки, распаковка DOCX, индексация | **НЕТ:** S3 Event Notifications отсутствуют | **ДА:** временный объект пишется в `_rox_tmp_staging/<upload_id>` вне штатного `ObjectCreated`; фиксация и бизнес-событие происходят атомарно после верификации SHA-256 |
| **Конфликт одинаковых имён** | Ключ однозначно адресует одну версию | **КРИТИЧЕСКИЙ БАГ:** берётся первый файл по `name` | **ДА:** адресация строго по уникальному `fileId` из `storage_object_providers`, имя файла `obj_<upload_id>.roxe` + `appProperties` с `rox_operation_id` |
| **Ретраи и обработка ошибок (`401`/`403`/`429`/`5xx`)** | Чёткое разделение retryable vs fail-closed | Не различает `403 quota` vs `403 perm` и `401 revoked` | **ДА:** `DriveApiError::classify_http`: `401` (`AuthRevoked`, fail-closed), `403` (`QuotaExceeded` vs `PermissionDenied` vs `RateLimited`), `429` (`Retry-After`, retryable), `5xx` и разрывы (`Disconnected`, retryable через offset probe) |
| **`PUBLIC_READ_BUCKETS`** | Запрещено для приватных данных | Присутствует как небезопасная опция | **ЗАПРЕЩЕНО:** публичные ACL Drive не создаются, ссылки Drive наружу не выдаются |
| **Проверка владельца диска** | Исключить запись на чужой Google Drive | Отсутствует | **ДА:** перед любой записью и созданием папок обязательный `about.get` со сверкой `emailAddress` с `ROX_DRIVE_EXPECTED_OWNER` (case-insensitive) И фиксированным `expected_owner_permission_id` (`OwnerMismatch` -> 0 папок, 0 файлов) |

---

## 3. Выбранный рабочий путь по типам данных

| Тип данных / артефакт | Целевое хранилище | Обоснование и особенности |
|---|---|---|
| **Markdown документы (live sync + снапшоты)** | Live-редактирование в `sync-service` (Loro / Durable Object); бинарные снапшоты и экспорты — через `StorageProvider` (`GoogleDrive` или `S3`) | Совместимость с `sync-service` сохраняется; снапшоты и версии шифруются конвертным AES-256-GCM при записи в Drive и поддерживают откат на S3 (`drive_writes_enabled=false`). |
| **DOCX (исходники и извлечённые части)** | Временная загрузка через `_rox_tmp_staging/<upload_id>` -> шифрование + `GoogleDriveAdapter` (или `S3`) -> извлечение/конвертация после подтверждения | Изолированный префикс `_rox_tmp_staging/` предотвращает преждевременный запуск `ObjectCreated` до проверки SHA-256 и квоты; исходный DOCX читается с полной проверкой целостности. |
| **PDF (исходные и результат конвертации DOCX -> PDF)** | `StorageProvider` (`GoogleDrive` с `EnvelopeCipher` или `S3`) | Конвертированный PDF сохраняется как отдельная версия со своим `upload_id` и учётом квоты; `GET Range` обслуживает просмотрщик PDF после аутентификации GCM + SHA-256. |
| **Вложения пользователей и Team (изображения, бинарные файлы)** | `StorageProvider` (`GoogleDrive` с resumable upload и `EnvelopeCipher` или `S3`) | Единый пайплайн: проверка `ROX_DRIVE_EXPECTED_OWNER` + `permissionId`, резерв квоты (`size_bytes + ENVELOPE_OVERHEAD_BYTES`), resumable upload, двойной SHA-256, `storage_object_providers`. |
| **Миниатюры, превью, временные staging-буферы** | **Локальный S3 / SeaweedFS** (`_rox_tmp_staging/` и кэш-префиксы), **НЕ Google Drive** | Высокий churn, короткий TTL и отсутствие ценности для долговременного хранения; в Drive не попадают и не тратят API-квоту Drive. |
| **БД PostgreSQL, WAL, индексы поиска (OpenSearch / Tantivy), Redis** | **Локальные диски / управляемая БД / S3-бэкапы**, **НИКОГДА Google Drive** | Требуют POSIX/блочной семантики, низкой задержки и транзакционной долговечности. |
| **Существующие (legacy) S3-объекты** | Чтение напрямую из S3 при отсутствии записи в `storage_object_providers`; пошаговый перенос через `migrate_object_s3_to_drive_verified` | Обратная совместимость 100%: старые ссылки продолжают работать без миграции; при переносе оригинал в S3 не удаляется до полной SHA-256 верификации в Drive и атомарного переключения указателя. |

---

## 4. Операционная безопасность, kill-switch и внешний блокер

1. **Остановка новых записей в Drive (`drive_writes_enabled=false`):**
   - `RoutedStorageProvider::set_drive_writes_enabled(false)` мгновенно переводит новые записи на `S3` (`WriteFreezeBehavior::FallbackToS3`) или блокирует новые записи в Drive (`WriteFreezeBehavior::RejectDriveWrites`).
   - Все ранее сохранённые и перенесённые объекты с `provider = 'google_drive'` в `storage_object_providers` продолжают читаться на 100% без деградации.
2. **Обратный перенос (`migrate_object_drive_to_s3_verified`):**
   - Поддержан верифицированный двусторонний перенос: расшифровка из Drive -> запись в S3 -> readback SHA-256 -> переключение указателя -> удаление из Drive только после подтверждения.
3. **Обязательная внешняя верификация перед включением в production (`blocked_external`):**
   - Текущий статус: **`storage_capacity_verified=false`**, **`blocked_external`**.
   - Для снятия блокера требуется вне кодовой базы:
     1. Выпустить серверный OAuth-токен с минимальным scope `https://www.googleapis.com/auth/drive.file` для аккаунта `ROX_DRIVE_EXPECTED_OWNER`.
     2. Выполнить контрольный `about.get` и зафиксировать `ROX_DRIVE_EXPECTED_OWNER_PERMISSION_ID` в секретах окружения и `physical_pool_state.expected_owner_permission_id`.
     3. Подтвердить фактические `storageQuota.limit`, `usage`, `usageInDrive`, `usageInDriveTrash` и установить `safety_margin_bytes` в `physical_pool_state`.
     4. Прогнать smoke-загрузку с `ROX_DRIVE_EXPECTED_OWNER` в тестовом окружении `Rox/<env>/` перед включением `drive_writes_enabled=true`.
