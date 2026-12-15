import { compileArithmetic } from '@app/lib/utils/arithmetic';

// Number inputs allow compact arithmetic but never field references.
export function evaluate(text: string): number | null {
  const expression = compileArithmetic(text.replace(/\s+/g, ''));
  return expression ? expression(() => undefined) : null;
}
