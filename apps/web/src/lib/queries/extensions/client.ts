import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { statusError } from '@core/util/safeFetch';
import { err, ok, type Result } from 'neverthrow';
import type {
  ApplyOutcomeDto,
  ApplyRoute,
  AuditPageDto,
  AuditQuery,
  CatalogPageDto,
  CatalogQuery,
  ChangeDto,
  ConsentReceiptDto,
  EffectiveSetDto,
  InstallHealthDto,
  PackageDetailDto,
  PermissionDto,
  PlanDto,
  ProfileDto,
  RevokeOutcomeDto,
  SafeModeEnterDto,
  SafeModeStateDto,
  TestBundleDto,
} from './types';

/**
 * A failed call: the service's snake_case code from the `ExtensionFailure`
 * body, or a transport code. `unreachable` means no answer (offline, or a
 * gateway that answered without a service body); the request may or may not
 * have reached the service.
 */
export type ExtensionApiError = { code: string; status?: number };
export type ExtensionApiResult<T> = Promise<Result<T, ExtensionApiError>>;

export type ExtensionRequest = {
  method: 'GET' | 'POST';
  /** Path under `/extensions`, already encoded. */
  path: string;
  body?: object;
  signal?: AbortSignal;
};

/** Sends one request and answers the parsed JSON body or the error. */
export type ExtensionTransport = (
  request: ExtensionRequest
) => Promise<Result<unknown, ExtensionApiError>>;

/** CSRF header the service requires on every non-GET request. */
export const EXTENSIONS_CSRF_HEADER = 'x-rox-extensions';

const GATEWAY_STATUSES = [502, 503, 504];

/**
 * Reads `{ code }` from an error body. The service answers 503 with a code
 * (`host_unavailable`, `catalog_stale`, `catalog_untrusted`); a gateway status
 * without one reads `unreachable`. Any other body keeps the HTTP status code.
 */
export async function errorFromResponse(
  response: Response
): Promise<ExtensionApiError> {
  const body: unknown = await response.json().catch(() => undefined);
  if (
    body &&
    typeof body === 'object' &&
    'code' in body &&
    typeof body.code === 'string' &&
    /^[a-z][a-z0-9_]*$/.test(body.code)
  )
    return { code: body.code, status: response.status };
  if (GATEWAY_STATUSES.includes(response.status))
    return { code: 'unreachable', status: response.status };
  return { code: statusError(response.status).code, status: response.status };
}

/** Production transport: bearer-token fetch to document-storage-service. */
export const documentStorageTransport: ExtensionTransport = async (request) => {
  let failure: ExtensionApiError | undefined;
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
  };
  if (request.method !== 'GET') headers[EXTENSIONS_CSRF_HEADER] = '1';
  const result = await fetchWithToken<object, string>(
    `${SERVER_HOSTS['document-storage-service']}/extensions${request.path}`,
    {
      method: request.method,
      headers,
      body: request.body ? JSON.stringify(request.body) : undefined,
      signal: request.signal,
      retry: { maxTries: 1 },
      errorResponseHandler: async (response) => {
        failure = await errorFromResponse(response);
        return { code: failure.code, message: failure.code };
      },
    }
  );
  if (result.isOk()) return ok(result.value);
  if (failure) return err(failure);
  const code = result.error[0]?.code;
  return err({
    code: code === 'NETWORK_ERROR' || !code ? 'unreachable' : code,
  });
};

function query(params: Record<string, string | number | undefined>): string {
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined && value !== '') search.set(key, String(value));
  }
  const text = search.toString();
  return text ? `?${text}` : '';
}

const segment = encodeURIComponent;

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

/**
 * The 15 routes of the management API (P9). Each method checks the one field
 * it depends on and answers `invalid_response` otherwise; the full shape is
 * the server's contract.
 */
export function createExtensionsClient(send: ExtensionTransport) {
  async function call<T>(
    request: ExtensionRequest,
    check: string | ((value: unknown) => boolean)
  ): ExtensionApiResult<T> {
    const result = await send(request);
    if (result.isErr()) return err(result.error);
    const valid =
      typeof check === 'string'
        ? isObject(result.value) && check in result.value
        : check(result.value);
    if (!valid) return err({ code: 'invalid_response' });
    return ok(result.value as T);
  }

  const profilePath = (profileId: string) => `/profiles/${segment(profileId)}`;
  const packagePath = (profileId: string, packageId: string) =>
    `${profilePath(profileId)}/packages/${segment(packageId)}`;

  return {
    /** 1. `GET /catalog?query&category&profileId` */
    catalog: (request: CatalogQuery, signal?: AbortSignal) =>
      call<CatalogPageDto>(
        { method: 'GET', path: `/catalog${query({ ...request })}`, signal },
        'items'
      ),
    /** 2. `GET /catalog/{package}?profileId` */
    packageDetail: (
      packageId: string,
      profileId?: string,
      signal?: AbortSignal
    ) =>
      call<PackageDetailDto>(
        {
          method: 'GET',
          path: `/catalog/${segment(packageId)}${query({ profileId })}`,
          signal,
        },
        'item'
      ),
    /** 3. `GET /profiles` */
    profiles: (signal?: AbortSignal) =>
      call<ProfileDto[]>(
        { method: 'GET', path: '/profiles', signal },
        Array.isArray
      ),
    /** 4. `POST /profiles/{profile}/plans` */
    plan: (profileId: string, changes: ChangeDto[]) =>
      call<PlanDto>(
        {
          method: 'POST',
          path: `${profilePath(profileId)}/plans`,
          body: { changes },
        },
        'planId'
      ),
    /** 5. `POST /profiles/{profile}/plans/{plan}/consent` */
    consent: (profileId: string, planId: string, digest: string) =>
      call<ConsentReceiptDto>(
        {
          method: 'POST',
          path: `${profilePath(profileId)}/plans/${segment(planId)}/consent`,
          body: { digest },
        },
        'consentId'
      ),
    /** 6-11. `POST /profiles/{profile}/packages/{package}/{install|enable|disable|update|rollback|remove}` */
    apply: (
      route: ApplyRoute,
      profileId: string,
      packageId: string,
      body: { planId: string; digest: string }
    ) =>
      call<ApplyOutcomeDto>(
        {
          method: 'POST',
          path: `${packagePath(profileId, packageId)}/${route}`,
          body,
        },
        'application'
      ),
    /** 12. `GET /profiles/{profile}/permissions` */
    permissions: (profileId: string, signal?: AbortSignal) =>
      call<PermissionDto[]>(
        {
          method: 'GET',
          path: `${profilePath(profileId)}/permissions`,
          signal,
        },
        Array.isArray
      ),
    /** 13. `POST /profiles/{profile}/packages/{package}/permissions/revoke` */
    revoke: (
      profileId: string,
      packageId: string,
      body: { operationId: string; capabilities: string[] }
    ) =>
      call<RevokeOutcomeDto>(
        {
          method: 'POST',
          path: `${packagePath(profileId, packageId)}/permissions/revoke`,
          body,
        },
        'revoked'
      ),
    /** 14. `GET /profiles/{profile}/diagnostics?packageId` */
    diagnostics: (
      profileId: string,
      packageId?: string,
      signal?: AbortSignal
    ) =>
      call<InstallHealthDto[]>(
        {
          method: 'GET',
          path: `${profilePath(profileId)}/diagnostics${query({ packageId })}`,
          signal,
        },
        Array.isArray
      ),
    /** 15. `GET /profiles/{profile}/audit?cursor&limit&packageId` */
    audit: (
      profileId: string,
      request: AuditQuery = {},
      signal?: AbortSignal
    ) =>
      call<AuditPageDto>(
        {
          method: 'GET',
          path: `${profilePath(profileId)}/audit${query({ ...request })}`,
          signal,
        },
        'entries'
      ),
    /** 16. `GET /effective`: server-computed effective set for the caller. */
    effective: (signal?: AbortSignal) =>
      call<EffectiveSetDto>(
        { method: 'GET', path: '/effective', signal },
        (value) =>
          isObject(value) &&
          isObject(value.identity) &&
          typeof value.identity.userId === 'string' &&
          (value.identity.teamId === null ||
            value.identity.teamId === undefined ||
            typeof value.identity.teamId === 'string') &&
          typeof value.identity.profileId === 'string' &&
          Array.isArray(value.packages)
      ),
    /** `GET /test-bundles/{package}/{version}`: local environment only. */
    testBundle: (packageId: string, version: string, signal?: AbortSignal) =>
      call<TestBundleDto>(
        {
          method: 'GET',
          path: `/test-bundles/${encodeURIComponent(packageId)}/${encodeURIComponent(version)}`,
          signal,
        },
        (value) =>
          isObject(value) &&
          isObject(value.manifest) &&
          typeof value.workerSource === 'string' &&
          typeof value.workerSha256 === 'string'
      ),
    /** 17. `POST /safe-mode`: enter safe mode. Narrows rights, needs no consent. */
    enterSafeMode: (body: SafeModeEnterDto) =>
      call<SafeModeStateDto>(
        { method: 'POST', path: '/safe-mode', body },
        isObject
      ),
    /** 18. `POST /safe-mode/exit`: leave safe mode. A person only, after the confirmation. */
    exitSafeMode: () =>
      call<SafeModeStateDto>(
        { method: 'POST', path: '/safe-mode/exit', body: {} },
        isObject
      ),
  };
}

export type ExtensionsClient = ReturnType<typeof createExtensionsClient>;

/** The app's client; tests build their own over a fake transport. */
export const extensionsClient = createExtensionsClient(
  documentStorageTransport
);
