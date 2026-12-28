// Attach reviewed contracts to a repository snapshot. Never dispatch a handler.
import { execFileSync } from 'node:child_process';
import { realpathSync, statSync } from 'node:fs';
import { join, sep } from 'node:path';
import {
  GraphStore,
  hash,
} from '../../packages/sdk-mcp/scripts/graph-store.ts';

function link(directory, revision) {
  const root = realpathSync(join(import.meta.dirname, '../..'));
  const path = realpathSync(directory);
  if (path === root || path.startsWith(root + sep))
    throw new Error('store must be outside this checkout');
  for (const dir of [path, join(path, 'objects')]) {
    const info = statSync(dir);
    if (!info.isDirectory() || info.mode & 0o077 || realpathSync(dir) !== dir)
      throw new Error('expected private graph directories');
  }

  const store = new GraphStore(path);
  const { graph } = store.readRevision(revision);
  // Reread the local catalog with the same drift checks used by the planner.
  const tools = JSON.parse(
    execFileSync('python3', ['-B', 'genome.py', 'inventory'], {
      cwd: import.meta.dirname,
      maxBuffer: 16 * 1024 * 1024,
      encoding: 'utf8',
    })
  );
  const pending = [];
  for (const tool of tools) {
    if (tool.source !== 'projection') continue;
    const { key, sourceHash } = tool.definition;
    const label = `extension:${tool.package}@${tool.version}/${tool.operation}`;
    if (
      Object.hasOwn(graph.operations, label) ||
      Object.hasOwn(graph.definitions, label)
    )
      throw new Error('expected an unlinked snapshot, found ' + label);
    if (graph.operations[key] !== key || !Object.hasOwn(graph.definitions, key))
      throw new Error('missing handler ' + key);
    const handler = store.readDefinition(graph.definitions[key]);
    if (hash(handler.source) !== sourceHash)
      throw new Error('stale handler ' + key);
    pending.push({ label, key, tool });
  }

  // Validate all endpoints before writing the first immutable object.
  const links = [];
  for (const { label, key, tool } of pending) {
    const contract = store.putDefinition({
      source: JSON.stringify(tool),
      calls: [key],
      routes: [],
      boundaries: ['declared:' + key],
    });
    graph.definitions[label] = contract;
    graph.operations[label] = label;
    links.push({ label, contract, handler: key });
  }
  return {
    id: store.commit(graph, [revision]),
    parent: revision,
    coverage: 'partial',
    linked: links.length,
    unlinked: tools.length - links.length,
    links,
  };
}

try {
  if (process.argv.length !== 4) throw new Error('expected STORE REVISION');
  const output = link(process.argv[2], process.argv[3]);
  console.log(JSON.stringify(output, null, 2));
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
