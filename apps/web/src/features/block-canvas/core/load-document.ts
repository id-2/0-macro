import {
  type CanvasFile,
  canvasVersion,
  readCanvasFile,
} from './document-format';
import { isJsonCanvas, jsonCanvasToLegacy } from './json-canvas';
import { type LegacyTextCodec, migrateLegacyCanvas } from './migrate-legacy';

export type CanvasLoadResult =
  | { kind: 'next'; file: CanvasFile }
  | { kind: 'error'; message: string };

export function loadCanvasFile(
  value: unknown,
  text: LegacyTextCodec
): CanvasLoadResult {
  try {
    if (isJsonCanvas(value)) {
      const file = migrateLegacyCanvas(jsonCanvasToLegacy(value), text);
      return {
        kind: 'next',
        file: { ...file, legacy: { version: 1, source: value, notes: [] } },
      };
    }
    return {
      kind: 'next',
      file:
        canvasVersion(value) === 2
          ? readCanvasFile(value)
          : migrateLegacyCanvas(value, text),
    };
  } catch (error) {
    return {
      kind: 'error',
      message: error instanceof Error ? error.message : 'Could not open canvas',
    };
  }
}
