import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import ts from 'typescript6';
import { z } from 'zod';
import {
  type GraphDefinition,
  type GraphSnapshot,
  type GraphStore,
  hash,
  publish,
} from './graph-store';

const options: ts.CompilerOptions = {
  target: ts.ScriptTarget.ES2022,
  module: ts.ModuleKind.ESNext,
  isolatedModules: true,
  newLine: ts.NewLineKind.LineFeed,
};
const artifact = z.strictObject({
  key: z.string(),
  output: z.string(),
  checksum: z.string(),
});

// The input includes every option used for isolated transpilation. Never
// reuse diagnostics for imported types or permissions through this cache.
export function emit(directory: string, fileName: string, source: string) {
  const dir = join(directory, 'emit');
  mkdirSync(dir, { recursive: true, mode: 0o700 });
  const key = hash(JSON.stringify([ts.version, options, fileName, source]));
  const path = join(dir, key);
  if (existsSync(path)) {
    const entry = artifact.parse(JSON.parse(readFileSync(path, 'utf8')));
    if (entry.key !== key || hash(entry.output) !== entry.checksum)
      throw new Error('Invalid cached output');
    return { key, hit: true, bytes: Buffer.byteLength(entry.output) };
  }
  const result = ts.transpileModule(source, {
    compilerOptions: options,
    fileName,
    reportDiagnostics: true,
  });
  const errors = result.diagnostics?.filter(
    (d) => d.category === ts.DiagnosticCategory.Error
  );
  if (errors?.length)
    throw new Error(
      errors
        .map(
          (d) =>
            'TS' +
            d.code +
            ' ' +
            ts.flattenDiagnosticMessageText(d.messageText, ' ')
        )
        .join('\n')
    );
  const output = result.outputText;
  publish(path, JSON.stringify({ key, output, checksum: hash(output) }));
  return { key, hit: false, bytes: Buffer.byteLength(output) };
}

// A definition may lack its surrounding class or expression context. These
// snippets are only for syntax checks. Module builds use the original files.
function isolated(node: GraphDefinition) {
  switch (node.form) {
    case 'method':
      return 'class Scope {\n' + node.source + '\n}';
    case 'expression':
      return 'const value = (\n' + node.source + '\n);';
    default:
      return node.source;
  }
}

export function checkGraph(
  store: GraphStore,
  graph: GraphSnapshot,
  operation?: string
) {
  const definitions =
    operation === undefined
      ? Object.keys(graph.definitions)
      : Object.keys(store.slice(graph, operation).definitions);
  const checked = new Set<string>();
  let hits = 0;
  const errors = [];
  for (const name of definitions) {
    const id = graph.definitions[name];
    if (!id) throw new Error('Missing definition ' + name);
    if (checked.has(id)) continue;
    checked.add(id);
    const node = store.readDefinition(id);
    try {
      if (emit(store.directory, 'snippet.ts', isolated(node)).hit) hits++;
    } catch (error) {
      if (!(error instanceof Error)) throw error;
      errors.push({ name, message: error.message });
    }
  }
  return {
    checked: checked.size,
    hits,
    compiled: checked.size - hits - errors.length,
    errors,
  };
}

export function buildSdk(store: GraphStore, sdkRoot: string) {
  const config = ts.readConfigFile(
    join(sdkRoot, 'tsconfig.build.json'),
    ts.sys.readFile
  );
  if (config.error)
    throw new Error(
      ts.flattenDiagnosticMessageText(config.error.messageText, '\n')
    );
  const project = ts.parseJsonConfigFileContent(config.config, ts.sys, sdkRoot);
  if (project.errors.length)
    throw new Error(
      project.errors
        .map(({ messageText }) =>
          ts.flattenDiagnosticMessageText(messageText, '\n')
        )
        .join('\n')
    );
  const files = project.fileNames
    .filter((file) => !file.endsWith('.test.ts') && !file.endsWith('.d.ts'))
    .sort();
  const outputs = [];
  let hits = 0;
  for (const file of files) {
    const name = relative(sdkRoot, file).split(sep).join('/');
    const { key, hit, bytes } = emit(
      store.directory,
      name,
      readFileSync(file, 'utf8')
    );
    if (hit) hits++;
    outputs.push({ name, key, bytes });
  }
  return {
    modules: files.length,
    hits,
    compiled: files.length - hits,
    outputs,
  };
}
