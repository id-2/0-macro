---
type: Groma Flow
title: Синхронизация документа через DSS
groma:
  id: sync-a-document-through-dss
---

При включённом sync-via-gateway клиент использует один multiplexed WebSocket к DSS. DSS проксирует кадры в sync-service, а Durable Object документа проверяет scoped token и владеет состоянием.

## Steps

| From | To | Action |
| --- | --- | --- |
| [Участник](../actors/workspace-member.md) | [Sync source factory](../systems/rox/containers/rox-web/components/helpers.md) | Открыть документ |
| [Sync source factory](../systems/rox/containers/rox-web/components/helpers.md) | [SyncRouterTransport](../systems/rox/components/router.md) | Выбрать gateway transport |
| [SyncRouterTransport](../systems/rox/components/router.md) | [DSS `/sync/ws`](../systems/rox/containers/document-storage-service/components/sync.md) | Открыть router WebSocket |
| [DSS `/sync/ws`](../systems/rox/containers/document-storage-service/components/sync.md) | [Sync Worker](../systems/rox/containers/sync-service/components/worker.md) | Проксировать document frames |
| [Sync Worker](../systems/rox/containers/sync-service/components/worker.md) | [Durable Object](../systems/rox/containers/sync-service/components/durable-object.md) | Выбрать комнату документа |
