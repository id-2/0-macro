import { createOpenAI } from '@ai-sdk/openai';
import { type LanguageModelMiddleware, wrapLanguageModel } from 'ai';
import type { Env } from './env';
import {
  type ProviderModel,
  reportingAccountFailures,
} from './provider-account';

/**
 * Rox's own AI gateway (OpenAI-compatible Chat Completions), the same one the
 * agent servers fall back to: `ROX_DEFAULT_*` and `COMPATIBLE_MAX_TOKENS` in
 * crates/ai/primitives/agent_loop/src/model/router.rs. Keep the two in step.
 */
const ROX_GATEWAY_MODEL = 'rox-r1-max';
const ROX_GATEWAY_URL = 'https://api.rox.one/v1';
/** Left out, a compatible host applies its own, often small, output limit. */
const MAX_OUTPUT_TOKENS = 16_000;

/** One model call, answer included. A host that never answers would otherwise
 *  hold the edit open for good: workerd does not report a client that left. */
const CALL_TIMEOUT_MS = 180_000;

type GatewayOptions = {
  /** Time for all calls of this model together, counted from now. */
  budgetMs?: number;
  callTimeoutMs?: number;
};

/** The gateway's model when `ROX_API_KEY` is set, otherwise undefined. */
export function roxGatewayModel(
  env: Pick<Env, 'ROX_API_KEY' | 'ROX_API_BASE'>,
  {
    budgetMs = Number.POSITIVE_INFINITY,
    callTimeoutMs = CALL_TIMEOUT_MS,
  }: GatewayOptions = {}
): ProviderModel | undefined {
  const apiKey = env.ROX_API_KEY.trim();
  if (!apiKey) return undefined;
  const deadline = Date.now() + budgetMs;
  const provider = createOpenAI({
    name: 'rox',
    apiKey,
    baseURL: env.ROX_API_BASE.trim() || ROX_GATEWAY_URL,
    fetch: ((input, init) =>
      callGateway(
        input,
        init,
        Math.max(0, Math.min(callTimeoutMs, deadline - Date.now()))
      )) as typeof fetch,
  });
  return wrapLanguageModel({
    model: reportingAccountFailures('rox', provider.chat(ROX_GATEWAY_MODEL)),
    middleware: outputLimit,
  });
}

const outputLimit: LanguageModelMiddleware = {
  specificationVersion: 'v3',
  transformParams: async ({ params }) => ({
    ...params,
    maxOutputTokens: MAX_OUTPUT_TOKENS,
  }),
};

async function callGateway(
  input: RequestInfo | URL,
  init: RequestInit | undefined,
  timeoutMs: number
): Promise<Response> {
  const timeout = AbortSignal.timeout(timeoutMs);
  const send = (body = init?.body) =>
    fetch(input, {
      ...init,
      body,
      // The document must not follow a redirect to another host.
      redirect: 'manual',
      signal: init?.signal ? AbortSignal.any([init.signal, timeout]) : timeout,
    });
  const response = await send();
  const relaxed = await withoutForcedTool(init?.body, response);
  return relaxed === undefined ? response : send(relaxed);
}

/**
 * The first step of an edit forces a tool call, which some reasoning models
 * refuse outright. When that is what `response` refused, the same request with
 * the choice left to the model.
 */
async function withoutForcedTool(
  body: RequestInit['body'],
  response: Response
): Promise<string | undefined> {
  if (response.status !== 400 && response.status !== 422) return;
  if (typeof body !== 'string') return;
  const request = JSON.parse(body) as { tool_choice?: unknown };
  if (request.tool_choice !== 'required') return;
  if (!/tool.?choice/i.test(await response.clone().text())) return;
  return JSON.stringify({ ...request, tool_choice: 'auto' });
}
