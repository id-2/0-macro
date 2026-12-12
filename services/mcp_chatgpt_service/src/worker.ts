import {
  createWorkerTraceConfig,
  instrument,
} from '@rox-one/observability/worker';
import { handlerFor } from './app';
import type { Bindings } from './config';

function fetch(request: Request, env: Bindings): Promise<Response> {
  return handlerFor(env)(request);
}

// instrument() opens a root span per request, propagates traceparent and
// flushes spans after the response.
export default instrument({ fetch }, (env: Bindings) =>
  createWorkerTraceConfig({
    serviceName: 'mcp-chatgpt-worker',
    environment: env.ENVIRONMENT ?? 'local',
    tracesUrl: env.OTEL_EXPORTER_OTLP_ENDPOINT,
    tracesHeaders: env.DD_API_KEY
      ? { 'dd-api-key': env.DD_API_KEY }
      : undefined,
  })
);
