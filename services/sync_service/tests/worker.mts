/**
 * The built sync worker under Miniflare. Free of vitest, so the browser tests in
 * apps/web/tests/functional can start it too.
 */
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
import jwt from 'jsonwebtoken';
import { Miniflare, type MiniflareOptions } from 'miniflare';

export const INTERNAL_API_SECRET = 'local';

const serviceDir = fileURLToPath(new URL('..', import.meta.url)).replace(/\/$/, '');

async function migrateDatabase(mf: Miniflare) {
  const db = await mf.getD1Database("USER_PEER_MAPPING");
  const migrationsDir = `${serviceDir}/database/user-peer-mapping/migrations`;
  for (const file of fs.readdirSync(migrationsDir).sort()) {
    const migration = fs.readFileSync(`${migrationsDir}/${file}`, "utf8");
    const statements = migration
      .split(";")
      .map((statement) => statement.trim())
      .filter((statement) => statement.length > 0);

    for (const statement of statements) {
      await db.prepare(statement).run();
    }
  }
}

export async function setupMiniflare(
  options: {
    persistPath?: string;
    migrate?: boolean;
    dssUrl?: string;
    lexicalServiceUrl?: string;
    lexicalServiceAuthKey?: string | null;
    fetchMock?: MiniflareOptions['fetchMock'];
  } = {},
) {
  const persist = (name: string) => options.persistPath ? `${options.persistPath}/${name}` : false;
  const mf = new Miniflare({
    d1Databases: {
      USER_PEER_MAPPING: 'user-peer-mapping-database-id',
    },
    rootPath: serviceDir,
    scriptPath: "./build/worker/shim.mjs",
    modulesRoot: ".",
    modules: true,
    modulesRules: [
      { type: "ESModule", include: ["**/build/index.js"] },
      { type: "CompiledWasm", include: ["**/*.wasm"], fallthrough: true },
    ],
    durableObjects: {
      DOCUMENT_SYNC_SESSION: { className: "DocumentSyncSession", useSQLite: true},
    },
    r2Buckets: {
      DOCUMENT_SNAPSHOT_BUCKET: "document-snapshot-bucket",
    },
    kvNamespaces: {
      DOCUMENT_VERSIONING_KV: "document-versioning-kv",
      SNAPSHOT_STORE_KV: "snapshot-store-kv-test",
    },
    cachePersist: false,
    workflowsPersist: false,
    durableObjectsPersist: persist('objects'),
    d1Persist: persist('d1'),
    kvPersist: persist('kv'),
    r2Persist: persist('r2'),
    fetchMock: options.fetchMock,
    bindings: {
      ...(options.fetchMock ? { DSS_URL: "https://dss.test", DSS_INTERNAL_AUTH_KEY: "local" } : {}),
      DOCUMENT_PERMISSIONS_SECRET: "local",
      INTERNAL_API_SECRET_KEY: "INTERNAL_API_SECRET",
      INTERNAL_API_SECRET,
      SPS_API_SECRET_KEY: "local",
      SPS_URL: "http://localhost:8092",
      local:true,
      ...(options.dssUrl ? { DSS_URL: options.dssUrl, DSS_INTERNAL_AUTH_KEY: "local" } : {}),
      ...(options.lexicalServiceUrl
        ? { LEXICAL_SERVICE_URL: options.lexicalServiceUrl, ...(options.lexicalServiceAuthKey === null ? {} : { LEXICAL_SERVICE_AUTH_KEY: options.lexicalServiceAuthKey ?? "lexical-key" }) }
        : {}),
    },
    compatibilityDate: '2025-03-05'
  });

  if (options.migrate !== false) await migrateDatabase(mf);

  return mf;
}

export function getTokenForDocument(
  documentId: string,
  userId: string,
  permissionLevel: 'view' | 'edit' | 'owner' | 'comment'
): string {
  const token = jwt.sign({
    user_id: userId,
    document_id: documentId,
    access_level: permissionLevel,
    exp: Math.floor(Date.now() / 1000) + 60,
  }, "local")

  return token;
}
