import type ts from 'typescript6';
import type { capabilityIndex } from './capabilities';
import { effectReport } from './effect-report';
import { snapshot } from './graph-snapshot';
import { integrations } from './integrations';
import { proposals } from './proposals';

export function report(
  sdkRoot: string,
  program: ts.Program,
  index: ReturnType<typeof capabilityIndex>,
  symbols?: Map<string, ts.Node>
) {
  if (symbols)
    return snapshot(sdkRoot, program, index, symbols, process.argv.slice(3));
  switch (process.argv[2]) {
    case '--capabilities':
      return index;
    case '--proposals':
      return proposals(sdkRoot, index, process.argv[3]);
    case '--effects':
      return effectReport(sdkRoot, index, process.argv.slice(3));
    case '--integrations':
      return integrations(sdkRoot, index);
    default:
      throw new Error('Unknown report');
  }
}
