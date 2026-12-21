import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import ts from 'typescript6';
import { describe, expect, it } from 'vitest';
import { OTHER_PAYMENT_OPERATIONS, PAID_OPERATIONS } from '../scripts/paid';

const SPECS = join(import.meta.dirname, '../../sdk/specs');
const types: {
  files: Record<string, string>;
  free: Record<string, string>;
} = JSON.parse(
  readFileSync(join(import.meta.dirname, '../dist/sdk-types.json'), 'utf8')
);

/** The errors a step body gives against one set of declarations. */
function errors(body: string, files: Record<string, string>): string[] {
  const step = '/step.ts';
  const sources: Record<string, string> = {
    [step]: `import type { Macro } from '/sdk/src/macro';\nexport async function main({ macro }: { macro: Macro }) {\n${body}\n}\n`,
  };
  for (const [path, text] of Object.entries(files))
    sources[`/sdk/${path}`] = text;
  const options: ts.CompilerOptions = {
    strict: true,
    noEmit: true,
    skipLibCheck: true,
    target: ts.ScriptTarget.ESNext,
    module: ts.ModuleKind.ESNext,
    moduleResolution: ts.ModuleResolutionKind.Bundler,
    types: [],
  };
  const host = ts.createCompilerHost(options);
  const { fileExists, readFile, getSourceFile } = host;
  host.fileExists = (path) => path in sources || fileExists(path);
  host.readFile = (path) => sources[path] ?? readFile(path);
  host.getSourceFile = (path, version, ...rest) =>
    path in sources
      ? ts.createSourceFile(path, sources[path] ?? '', version)
      : getSourceFile(path, version, ...rest);
  host.directoryExists = undefined;
  const program = ts.createProgram([step], options, host);
  return program
    .getSemanticDiagnostics(program.getSourceFile(step))
    .map((found) => ts.flattenDiagnosticMessageText(found.messageText, ' '));
}

describe('paid SDK methods', () => {
  it('classifies every operation that can ask for payment', () => {
    const unclassified = readdirSync(SPECS)
      .filter((file) => file.endsWith('.json'))
      .flatMap((file) => {
        const spec = JSON.parse(readFileSync(join(SPECS, file), 'utf8'));
        const operations: { operationId?: string; responses?: object }[] =
          Object.values<object>(spec.paths).flatMap((path) =>
            Object.values(path)
          );
        return operations
          .filter((operation) => '402' in (operation.responses ?? {}))
          .map((operation) => {
            const name = operation.operationId?.replace(/_+(\w)/g, (_, next) =>
              next.toUpperCase()
            );
            return `${file.replace('.json', '')}.${name}`;
          });
      })
      .filter(
        (operation) =>
          !PAID_OPERATIONS.has(operation) &&
          !OTHER_PAYMENT_OPERATIONS.has(operation)
      );
    expect(unclassified).toEqual([]);
  });

  it.each([
    [
      'a direct call',
      "await macro.ai.decide({ input: 'x', questions: { a: 'Is it?' } });",
    ],
    [
      'a renamed namespace',
      "const { web: w } = macro; await w.search('news');",
    ],
    [
      'a method taken off its object',
      "const { generate } = macro.images; await generate({ prompt: 'a cat' });",
    ],
    [
      'an entity reached through others',
      "const doc = macro.documents.byId('d'); await doc.edit('Shorten it');",
    ],
    ['a new session', 'await macro.agentSessions.createManaged();'],
    [
      'the generated client',
      "await macro._client.cognition.searchWeb({ body: { query: 'news' } });",
    ],
  ])('finds %s', (_, body) => {
    expect(errors(body, types.files)).toEqual([]);
    expect(errors(body, { ...types.files, ...types.free })).not.toEqual([]);
  });

  it('leaves code that spends nothing alone', () => {
    const body = `
      // macro.ai.decide in a comment, and 'macro.ai' in text
      const ai = { decide: () => 'macro.ai.decide' };
      ai.decide();
      await macro.me.profilePicture();
      await macro.tasks.search('invoice').next();
      for await (const task of macro.tasks.search('invoice')) return task.id;
    `;
    expect(errors(body, types.files)).toEqual([]);
    expect(errors(body, { ...types.files, ...types.free })).toEqual([]);
  });
});
