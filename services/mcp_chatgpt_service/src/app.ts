import { createHash } from 'node:crypto';
import { Server } from '@modelcontextprotocol/sdk/server/index.js';
import { WebStandardStreamableHTTPServerTransport } from '@modelcontextprotocol/sdk/server/webStandardStreamableHttp.js';
import {
  CallToolRequestSchema,
  ErrorCode,
  GetPromptRequestSchema,
  type GetPromptResult,
  GetPromptResultSchema,
  ListPromptsRequestSchema,
  ListToolsRequestSchema,
  ListToolsResultSchema,
  McpError,
} from '@modelcontextprotocol/sdk/types.js';
import { type Span, Telemetry } from '@rox-one/observability';
import {
  buildTools,
  catalog,
  errorResult,
  handleClasses,
  InputValidators,
  OPERATION_INPUT,
  type Operation,
  OperationError,
  type OperationResult,
  type PolicyAssessment,
  runOperation,
  type Tool,
  type ToolGrouping,
} from '@rox-one/sdk-mcp';
import { match } from 'ts-pattern';
import { HOSTS, type ServiceName } from '../../../packages/sdk/src/config';
import { Macro } from '../../../packages/sdk/src/macro';
import {
  APPROVAL_META,
  policyFor,
  purgeTarget,
  type Receipt,
} from './approval';
import { type Bindings, type Config, type Profile, parseConfig } from './config';
import {
  keyBytes,
  PersonTokenError,
  type PersonTokens,
  personTokenKey,
} from './person-tokens';

/** Where MCP clients discover this resource server's authorization server. */
export const PROTECTED_RESOURCE_PATH = '/.well-known/oauth-protected-resource';

/** Where OpenAI checks that the app's MCP server is on a domain it owns. */
export const OPENAI_APPS_CHALLENGE_PATH = '/.well-known/openai-apps-challenge';

const SERVER_INFO = { name: 'macro', title: 'Macro', version: '1.0.0' };
const SETUP_PROMPT = 'rox-setup';
const START_INSTRUCTIONS =
  'When the user asks to set up Rox, call rox_onboarding_status and rox_onboarding_start (or use /rox-setup). Ask before importing and do not copy secrets.';
const SETUP_TOOLS = {
  rox_onboarding_status: true,
  rox_onboarding_start: true,
  rox_onboarding_advance: true,
  rox_onboarding_import_memory: true,
  rox_onboarding_import_sessions: true,
  rox_onboarding_connections: true,
  rox_onboarding_request_connections: true,
  rox_onboarding_workspace: true,
};

/** The tool that turns person tokens back into names and emails. */
export const PEOPLE_TOOL = 'people_read';

const MAX_PEOPLE = 20;

const PEOPLE_LISTED = {
  name: PEOPLE_TOOL,
  title: 'Look up people',
  description:
    "Other tools return people as tokens (person_u_… for a Macro user, person_e_… for an email address) instead of their user ids and emails. Pass those tokens back as they are wherever a tool takes a user id or email (assigning, mentioning, sharing, filtering by person). Call this tool only when the user asks for someone's contact details or needs their email address: it returns each token's name and email.",
  inputSchema: {
    type: 'object' as const,
    properties: {
      tokens: {
        type: 'array',
        items: { type: 'string' },
        minItems: 1,
        maxItems: MAX_PEOPLE,
        description: 'Person tokens from earlier results.',
      },
    },
    required: ['tokens'],
    additionalProperties: false,
  },
  annotations: {
    title: 'Look up people',
    readOnlyHint: true,
    destructiveHint: false,
    idempotentHint: true,
    openWorldHint: false,
  },
};

// The instrumented environment can be a fresh proxy on every request.
// Keep one handler per isolate until a binding used by the handler rotates.
let cached:
  | { values: (string | undefined)[]; handle: ReturnType<typeof createHandler> }
  | undefined;
export function handlerFor(env: Bindings) {
  const values = [
    env.ENVIRONMENT,
    env.ROX_ENV,
    env.ROX_HOSTS,
    env.RESOURCE_URL,
    env.AUTHORIZATION_SERVER_URL,
    env.TOOL_GROUPING,
    env.PERSON_TOKEN_KEY,
    env.OPENAI_APPS_CHALLENGE,
    env.EFFECT_POLICY_MODE,
    env.EFFECT_POLICY_PROFILES,
  ];
  if (cached && values.every((value, index) => value === cached?.values[index]))
    return cached.handle;
  const handle = createHandler(parseConfig(env));
  cached = { values, handle };
  return handle;
}

const MAX_VIEWERS = 1000;

/**
 * A short digest naming which profiles decided a call, so a shadow
 * measurement covers one revision. Approval keys are left out; bearer
 * hashes are digests already.
 */
function profilesRevision(profiles: ReadonlyMap<string, Profile>) {
  const shape = [...profiles.values()].map((profile) => [
    profile.bearerHash,
    profile.operations,
    profile.effects ?? null,
    profile.approval?.channel ?? null,
  ]);
  return createHash('sha256').update(JSON.stringify(shape)).digest('hex').slice(0, 12);
}

async function bearerKey(token: string) {
  const digest = await crypto.subtle.digest(
    'SHA-256',
    new TextEncoder().encode(token)
  );
  return btoa(String.fromCharCode(...new Uint8Array(digest)));
}

function isServiceName(name: string): name is ServiceName {
  return name in HOSTS.local;
}

function bearerToken(request: Request) {
  const header = request.headers.get('authorization') ?? '';
  const token = /^Bearer\s+(\S+)$/i.exec(header)?.[1];
  return token || undefined;
}

/**
 * The operation a tool call names, and the inputs left for it. A `method`
 * tool is its one operation; an `entity` tool names it in `op`, even when it
 * has only one.
 */
function selectOperation(
  grouping: ToolGrouping,
  tool: Tool,
  args: Readonly<Record<string, unknown>>
): { operation: Operation; input: Record<string, unknown> } | undefined {
  if (grouping === 'method') {
    const [only] = tool.operations.values();
    return only ? { operation: only, input: { ...args } } : undefined;
  }
  const { [OPERATION_INPUT]: name, ...input } = args;
  const operation =
    typeof name === 'string' ? tool.operations.get(name) : undefined;
  return operation ? { operation, input } : undefined;
}

function protectedResourceMetadata(config: Config) {
  return {
    resource: config.RESOURCE_URL,
    authorization_servers: [config.AUTHORIZATION_SERVER_URL],
    bearer_methods_supported: ['header'],
    resource_name: 'Macro',
  };
}

/** The 401 that sends an MCP client to the authorization server (RFC 9728). */
function unauthorized(config: Config) {
  const metadata = new URL(
    `${PROTECTED_RESOURCE_PATH}${new URL(config.RESOURCE_URL).pathname}`,
    config.RESOURCE_URL
  );
  return Response.json(
    { error: 'invalid_token', error_description: 'Sign in to Macro.' },
    {
      status: 401,
      headers: {
        'www-authenticate': `Bearer resource_metadata="${metadata.href}"`,
      },
    }
  );
}

function outcome(result: OperationResult) {
  const error = result.structuredContent.error;
  return typeof error === 'object' && error !== null && 'code' in error
    ? String(error.code)
    : 'ok';
}

function traceToolCall(
  run: (span: Pick<Span, 'setAttr'>) => Promise<OperationResult>
) {
  return Telemetry.span('mcp_chatgpt.tool_call', run);
}

/**
 * The Worker's request handler: protected-resource metadata, and the MCP
 * endpoint, a stateless Streamable HTTP server whose tools run the SDK as
 * the bearer token's user.
 */
export function createHandler(config: Config, withToolSpan = traceToolCall) {
  const tools = buildTools(catalog, config.TOOL_GROUPING);
  const toolsByName = new Map(tools.map((tool) => [tool.name, tool]));
  const listed = tools.map(
    ({ name, title, description, inputSchema, annotations }) => ({
      name,
      title,
      description,
      inputSchema: { ...inputSchema, type: 'object' as const },
      annotations,
    })
  );
  const validators = new InputValidators(catalog);
  const hosts = Object.fromEntries(
    Object.entries(config.ROX_HOSTS ?? {}).filter(([name]) =>
      isServiceName(name)
    )
  );
  const mcpPath = new URL(config.RESOURCE_URL).pathname;
  const personKey = personTokenKey(
    (config.PERSON_TOKEN_KEY && keyBytes(config.PERSON_TOKEN_KEY)) ||
      crypto.getRandomValues(new Uint8Array(32))
  );

  const mode = config.EFFECT_POLICY_MODE;
  const profiles = mode === 'off' ? undefined : config.EFFECT_POLICY_PROFILES;
  const revision = profiles ? profilesRevision(profiles) : 'none';
  const viewers = new Map<string, Promise<string>>();
  const bridgeUrl = `${config.AUTHORIZATION_SERVER_URL.replace(/\/+$/, '')}/chatgpt-mcp`;

  async function bridge(
    token: string,
    method: string,
    params: Record<string, unknown>
  ) {
    const response = await fetch(bridgeUrl, {
      method: 'POST',
      redirect: 'error',
      headers: {
        accept: 'application/json, text/event-stream',
        'content-type': 'application/json',
        'mcp-protocol-version': '2025-11-25',
        authorization: `Bearer ${token}`,
      },
      body: JSON.stringify({ jsonrpc: '2.0', id: 1, method, params }),
      signal: AbortSignal.timeout(20_000),
    });
    if (response.status === 401 || response.status === 403) return undefined;
    if (!response.ok) throw new Error('Rox MCP bridge unavailable');
    const message = (await response.json()) as { result?: unknown };
    if (message.result === undefined) throw new Error('Rox MCP bridge failed');
    return message.result;
  }

  function record(
    span: Pick<Span, 'setAttr'>,
    { decision, reason, effects }: PolicyAssessment
  ) {
    span.setAttr('mcp.policy.mode', mode);
    span.setAttr('mcp.policy.version', '2');
    span.setAttr('mcp.policy.decision', decision);
    span.setAttr('mcp.policy.reason', reason);
    // Without profiles shadow cannot predict profile denials; a measurement
    // for enforce needs the profiles enforce will use.
    span.setAttr('mcp.policy.profiles', revision);
    if (effects.length) span.setAttr('mcp.policy.effects', effects.join(','));
  }

  function refuse(
    span: Pick<Span, 'setAttr'>,
    reason: PolicyAssessment['reason']
  ) {
    record(span, { decision: 'deny', reason, effects: [] });
    span.setAttr('mcp.outcome', 'forbidden');
    return errorResult(
      new OperationError('forbidden', 'Operation blocked by policy.')
    );
  }

  function macroFor(token: string) {
    return new Macro({
      token,
      env: config.ROX_ENV,
      ...(Object.keys(hosts).length ? { hosts } : {}),
    });
  }

  /** Person tokens for the bearer's user, who is looked up only when needed. */
  function personTokens(token: string): PersonTokens {
    return personKey(async () => {
      const key = await bearerKey(token);
      let viewer = viewers.get(key);
      if (!viewer) {
        if (viewers.size >= MAX_VIEWERS) viewers.clear();
        viewer = macroFor(token).myPrincipalId();
        viewer.catch(() => viewers.delete(key));
        viewers.set(key, viewer);
      }
      return viewer;
    });
  }

  /** `people_read`: each token's name and email, the only output that carries them. */
  async function lookUpPeople(
    args: Readonly<Record<string, unknown>>,
    token: string
  ): Promise<OperationResult> {
    const tokens = args.tokens;
    if (
      !Array.isArray(tokens) ||
      !tokens.length ||
      tokens.length > MAX_PEOPLE ||
      !tokens.every((item) => typeof item === 'string')
    )
      return errorResult(
        new OperationError(
          'invalid',
          `tokens: pass 1 to ${MAX_PEOPLE} person tokens`
        )
      );
    const people = personTokens(token);
    const macro = macroFor(token);
    const found = await Promise.all(
      tokens.map(async (personToken: string) => {
        try {
          const identifier = await people.open(personToken);
          const email = identifier.replace(/^macro\|/, '');
          if (identifier === email) return { token: personToken, email };
          const name = await macro.users
            .byId(identifier)
            .name()
            .catch(() => undefined);
          return { token: personToken, ...(name ? { name } : {}), email };
        } catch (error) {
          if (error instanceof PersonTokenError)
            return { token: personToken, error: error.message };
          throw error;
        }
      })
    );
    return {
      content: [
        {
          type: 'text',
          text: found
            .map((person) =>
              'email' in person
                ? `${person.token}: ${'name' in person ? `${person.name} <${person.email}>` : person.email}`
                : `${person.token}: ${person.error}`
            )
            .join('\n'),
        },
      ],
      structuredContent: { people: found },
    };
  }

  async function callTool(
    tool: Tool,
    args: Readonly<Record<string, unknown>>,
    token: string,
    supplied: unknown
  ): Promise<OperationResult> {
    return withToolSpan(async (span) => {
      span.setAttr('mcp.tool', tool.name);
      const selected = selectOperation(config.TOOL_GROUPING, tool, args);
      if (!selected) {
        span.setAttr('mcp.outcome', 'invalid');
        return errorResult(
          new OperationError(
            'invalid',
            `Pass ${OPERATION_INPUT} as one of: ${[...tool.operations.keys()].join(', ')}`
          )
        );
      }
      span.setAttr('mcp.operation', selected.operation.name);
      span.setAttr('mcp.hint', selected.operation.hint);
      const profile = profiles?.get(await bearerKey(token));
      // A denied bearer must not trigger even an identity lookup.
      if (
        mode === 'enforce' &&
        !profile?.operations.includes(selected.operation.name)
      )
        return refuse(span, 'profile');
      const people = personTokens(token);
      let input: Record<string, unknown>;
      try {
        const revealed = await people.reveal(selected.input);
        input =
          typeof revealed === 'object' && revealed !== null
            ? { ...revealed }
            : {};
      } catch (error) {
        span.setAttr('mcp.outcome', 'invalid');
        if (error instanceof PersonTokenError)
          return errorResult(new OperationError('invalid', error.message));
        throw error;
      }
      const macro = macroFor(token);
      const { operation } = selected;
      let pending: Receipt | undefined;
      const document =
        mode === 'enforce' ? purgeTarget(operation, input) : undefined;
      if (mode === 'enforce' && supplied !== undefined && !document)
        return refuse(span, 'unsupported');

      const raw = await runOperation({
        operation,
        input,
        macro,
        catalog,
        classes: handleClasses,
        validators,
        policy: policyFor({
          config,
          profile,
          macro,
          operation,
          document,
          supplied,
          pending(value) {
            pending = value;
          },
        }),
        observePolicy:
          mode === 'off' ? undefined : (assessment) => record(span, assessment),
      });
      if (pending) {
        span.setAttr('mcp.outcome', 'confirmation_required');
        const blocked = errorResult(
          new OperationError(
            'forbidden',
            'Approval requested. After approval, retry the same call with its receipt.'
          )
        );
        return { ...blocked, _meta: { [APPROVAL_META]: pending } };
      }
      // ChatGPT sees people as tokens, never their user ids or emails.
      let result: OperationResult;
      try {
        result = (await people.conceal(raw)) as OperationResult;
      } catch {
        span.setAttr('mcp.outcome', 'internal');
        return errorResult(
          new OperationError(
            'internal',
            "Couldn't protect people in the result."
          )
        );
      }
      span.setAttr('mcp.outcome', outcome(result));
      return result;
    });
  }

  function mcpServer(token: string, prompt: GetPromptResult) {
    const active = prompt.messages.find((message) => message.content.type === 'text');
    const text = active?.content.type === 'text' ? active.content.text : '';
    const guidance = text.split('\n\n').find((section) => section.startsWith('Rox setup is in progress.'));
    const server = new Server(SERVER_INFO, {
      capabilities: { tools: {}, prompts: {} },
      instructions: guidance ? `${START_INSTRUCTIONS}\n\n${guidance}` : START_INSTRUCTIONS,
    });
    server.setRequestHandler(ListPromptsRequestSchema, () => ({
      prompts: [{
        name: SETUP_PROMPT,
        title: 'Set up Rox',
        description: 'Start or resume setting up your Rox workspace with your AI.',
      }],
    }));
    server.setRequestHandler(GetPromptRequestSchema, (request) => {
      if (request.params.name !== SETUP_PROMPT)
        throw new McpError(ErrorCode.InvalidParams, 'Unknown prompt');
      return prompt;
    });
    server.setRequestHandler(ListToolsRequestSchema, async () => {
      const bridged = ListToolsResultSchema.parse(await bridge(token, 'tools/list', {}));
      return { tools: [
        ...listed,
        PEOPLE_LISTED,
        ...bridged.tools.filter((tool) => Object.hasOwn(SETUP_TOOLS, tool.name)),
      ] };
    });
    server.setRequestHandler(CallToolRequestSchema, async (request) => {
      if (Object.hasOwn(SETUP_TOOLS, request.params.name))
        return withToolSpan(async (span) => {
          span.setAttr('mcp.tool', request.params.name);
          const listed = profiles?.get(await bearerKey(token))?.operations.includes(request.params.name);
          if (mode === 'enforce' && !listed) return refuse(span, 'profile');
          // Shadow predicts what enforce does: setup tools run when listed.
          if (mode === 'shadow')
            record(span, {
              decision: listed ? 'allow' : 'deny',
              reason: profiles ? 'profile' : 'unmapped',
              effects: [],
            });
          const result = await bridge(token, 'tools/call', request.params);
          if (!result || typeof result !== 'object') {
            span.setAttr('mcp.outcome', 'forbidden');
            return errorResult(new OperationError('forbidden', 'Sign in to Rox again.'));
          }
          const concealed = (await personTokens(token).conceal(result)) as OperationResult;
          span.setAttr('mcp.outcome', 'isError' in result && result.isError ? 'error' : 'ok');
          return concealed;
        });
      if (request.params.name === PEOPLE_TOOL)
        return withToolSpan(async (span) => {
          span.setAttr('mcp.tool', PEOPLE_TOOL);
          if (mode === 'enforce') return refuse(span, 'unmapped');
          if (mode === 'shadow')
            record(span, { decision: 'deny', reason: 'unmapped', effects: [] });
          const result = await lookUpPeople(
            request.params.arguments ?? {},
            token
          );
          span.setAttr('mcp.outcome', outcome(result));
          return result;
        });
      const tool = toolsByName.get(request.params.name);
      if (!tool)
        throw new McpError(
          ErrorCode.InvalidParams,
          `Unknown tool ${request.params.name}`
        );
      return callTool(
        tool,
        request.params.arguments ?? {},
        token,
        request.params._meta?.[APPROVAL_META]
      );
    });
    return server;
  }

  return async function handle(request: Request): Promise<Response> {
    const { pathname } = new URL(request.url);
    if (pathname.startsWith(PROTECTED_RESOURCE_PATH))
      return Response.json(protectedResourceMetadata(config));
    if (pathname === OPENAI_APPS_CHALLENGE_PATH)
      return config.OPENAI_APPS_CHALLENGE
        ? new Response(config.OPENAI_APPS_CHALLENGE, {
            headers: { 'content-type': 'text/plain; charset=utf-8' },
          })
        : new Response('Not found', { status: 404 });
    if (pathname !== mcpPath) return new Response('Not found', { status: 404 });

    const token = bearerToken(request);
    if (!token) return unauthorized(config);

    let prompt: GetPromptResult;
    try {
      // A Bearer-looking header is not authentication. The same broker that
      // issued the credential verifies its signature, grant, and MCP scope
      // before the Worker forwards it, including discovery calls.
      const result = await bridge(token, 'prompts/get', { name: SETUP_PROMPT });
      if (!result) return unauthorized(config);
      prompt = GetPromptResultSchema.parse(result);
    } catch {
      return Response.json({ error: 'temporarily_unavailable' }, { status: 503 });
    }
    const server = mcpServer(token, prompt);
    const transport = new WebStandardStreamableHTTPServerTransport({
      sessionIdGenerator: undefined,
      enableJsonResponse: true,
    });
    await server.connect(transport);
    return match(request.method)
      .with('POST', 'GET', 'DELETE', () => transport.handleRequest(request))
      .otherwise(() => new Response('Method not allowed', { status: 405 }));
  };
}
