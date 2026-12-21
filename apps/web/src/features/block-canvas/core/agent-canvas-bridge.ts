export type CanvasShapeKind =
  | 'rectangle'
  | 'ellipse'
  | 'diamond'
  | 'text'
  | 'sticky';

export type CanvasConnectorAnchor =
  | 'center'
  | 'top'
  | 'right'
  | 'bottom'
  | 'left';

export type CanvasShape = {
  readonly id: string;
  readonly kind: CanvasShapeKind;
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly label?: string;
  readonly fill?: string;
  readonly stroke?: string;
  readonly strokeWidth?: number;
  readonly cornerRadius?: number;
  readonly metadata?: Readonly<Record<string, string | number | boolean>>;
};

export type CanvasConnector = {
  readonly id: string;
  readonly fromId: string;
  readonly toId: string;
  readonly fromAnchor?: CanvasConnectorAnchor;
  readonly toAnchor?: CanvasConnectorAnchor;
  readonly label?: string;
  readonly stroke?: string;
  readonly strokeWidth?: number;
};

export type CanvasSceneSnapshot = {
  readonly shapes: readonly CanvasShape[];
  readonly connectors: readonly CanvasConnector[];
};

export type CanvasSceneAdapter = {
  readonly getScene: () => CanvasSceneSnapshot;
  readonly setScene: (scene: CanvasSceneSnapshot) => void;
};

export type UpsertResult = {
  readonly scene: CanvasSceneSnapshot;
  readonly created: readonly string[];
  readonly updated: readonly string[];
};

export type ExportSvgOptions = {
  readonly padding?: number;
  readonly title?: string;
  readonly background?: string;
};

const VALID_SHAPE_KINDS: ReadonlySet<CanvasShapeKind> = new Set([
  'rectangle',
  'ellipse',
  'diamond',
  'text',
  'sticky',
]);

const VALID_ANCHORS: ReadonlySet<CanvasConnectorAnchor> = new Set([
  'center',
  'top',
  'right',
  'bottom',
  'left',
]);

const SAFE_COLOR_PATTERN =
  /^(?:none|transparent|currentColor|#[0-9a-fA-F]{3,4}|#[0-9a-fA-F]{6}|#[0-9a-fA-F]{8}|var\(--[a-zA-Z0-9_-]+\))$/;

const DISALLOWED_XML_CHARS =
  // biome-ignore lint/suspicious/noControlCharactersInRegex: XML 1.0 requires stripping disallowed control characters.
  /[\u0000-\u0008\u000B\u000C\u000E-\u001F\uFFFE\uFFFF]/g;

/** Escape text and attribute values for safe SVG/XML serialization. */
export function escapeSvgText(value: string): string {
  return value
    .replace(DISALLOWED_XML_CHARS, '')
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

/** Allow only safe CSS color literals or custom properties in exported SVG. */
export function sanitizeSvgColor(
  value: string | undefined,
  fallback: string
): string {
  if (!value) return fallback;
  const trimmed = value.trim();
  return SAFE_COLOR_PATTERN.test(trimmed) ? trimmed : fallback;
}

function cloneShape(shape: CanvasShape): CanvasShape {
  return {
    ...shape,
    ...(shape.metadata ? { metadata: { ...shape.metadata } } : {}),
  };
}

function cloneConnector(connector: CanvasConnector): CanvasConnector {
  return { ...connector };
}

function cloneScene(scene: CanvasSceneSnapshot): CanvasSceneSnapshot {
  return {
    shapes: scene.shapes.map(cloneShape),
    connectors: scene.connectors.map(cloneConnector),
  };
}

function assertNonEmptyId(id: string, kind: 'shape' | 'connector'): void {
  if (typeof id !== 'string' || id.trim().length === 0) {
    throw new Error(`Invalid ${kind} id: must be a non-empty string`);
  }
}

function validateShape(shape: CanvasShape): CanvasShape {
  assertNonEmptyId(shape.id, 'shape');
  if (!VALID_SHAPE_KINDS.has(shape.kind)) {
    throw new Error(`Unsupported shape kind for "${shape.id}"`);
  }
  if (!Number.isFinite(shape.x) || !Number.isFinite(shape.y)) {
    throw new Error(`Invalid coordinates for shape "${shape.id}"`);
  }
  if (
    !Number.isFinite(shape.width) ||
    !Number.isFinite(shape.height) ||
    shape.width <= 0 ||
    shape.height <= 0
  ) {
    throw new Error(`Invalid dimensions for shape "${shape.id}"`);
  }
  if (
    shape.strokeWidth !== undefined &&
    (!Number.isFinite(shape.strokeWidth) || shape.strokeWidth < 0)
  ) {
    throw new Error(`Invalid strokeWidth for shape "${shape.id}"`);
  }
  if (
    shape.cornerRadius !== undefined &&
    (!Number.isFinite(shape.cornerRadius) || shape.cornerRadius < 0)
  ) {
    throw new Error(`Invalid cornerRadius for shape "${shape.id}"`);
  }
  return cloneShape(shape);
}

function validateConnector(
  connector: CanvasConnector,
  shapeIds: ReadonlySet<string>
): CanvasConnector {
  assertNonEmptyId(connector.id, 'connector');
  if (!shapeIds.has(connector.fromId)) {
    throw new Error(
      `Connector "${connector.id}" references missing source shape "${connector.fromId}"`
    );
  }
  if (!shapeIds.has(connector.toId)) {
    throw new Error(
      `Connector "${connector.id}" references missing target shape "${connector.toId}"`
    );
  }
  if (
    connector.fromAnchor !== undefined &&
    !VALID_ANCHORS.has(connector.fromAnchor)
  ) {
    throw new Error(
      `Connector "${connector.id}" has invalid fromAnchor "${connector.fromAnchor}"`
    );
  }
  if (
    connector.toAnchor !== undefined &&
    !VALID_ANCHORS.has(connector.toAnchor)
  ) {
    throw new Error(
      `Connector "${connector.id}" has invalid toAnchor "${connector.toAnchor}"`
    );
  }
  if (
    connector.strokeWidth !== undefined &&
    (!Number.isFinite(connector.strokeWidth) || connector.strokeWidth < 0)
  ) {
    throw new Error(`Invalid strokeWidth for connector "${connector.id}"`);
  }
  return cloneConnector(connector);
}

function anchorPoint(
  shape: CanvasShape,
  anchor: CanvasConnectorAnchor = 'center'
): { x: number; y: number } {
  switch (anchor) {
    case 'top':
      return { x: shape.x + shape.width / 2, y: shape.y };
    case 'right':
      return { x: shape.x + shape.width, y: shape.y + shape.height / 2 };
    case 'bottom':
      return { x: shape.x + shape.width / 2, y: shape.y + shape.height };
    case 'left':
      return { x: shape.x, y: shape.y + shape.height / 2 };
    default:
      return { x: shape.x + shape.width / 2, y: shape.y + shape.height / 2 };
  }
}

function fmtNum(value: number): string {
  return Number.isInteger(value) ? String(value) : value.toFixed(2);
}

function renderShapeSvg(shape: CanvasShape): string {
  const idAttr = escapeSvgText(shape.id);
  const fill = sanitizeSvgColor(
    shape.fill,
    shape.kind === 'text'
      ? 'none'
      : shape.kind === 'sticky'
        ? '#fff7d1'
        : '#ffffff'
  );
  const stroke = sanitizeSvgColor(
    shape.stroke,
    shape.kind === 'text' ? 'none' : '#1f2937'
  );
  const strokeWidth = fmtNum(shape.strokeWidth ?? 1.5);
  const cx = shape.x + shape.width / 2;
  const cy = shape.y + shape.height / 2;
  const labelSvg = shape.label
    ? `<text x="${fmtNum(cx)}" y="${fmtNum(cy)}" fill="#111827" font-size="14" text-anchor="middle" dominant-baseline="central">${escapeSvgText(shape.label)}</text>`
    : '';

  switch (shape.kind) {
    case 'ellipse':
      return `<g data-shape-id="${idAttr}"><ellipse cx="${fmtNum(cx)}" cy="${fmtNum(cy)}" rx="${fmtNum(shape.width / 2)}" ry="${fmtNum(shape.height / 2)}" fill="${fill}" stroke="${stroke}" stroke-width="${strokeWidth}"/>${labelSvg}</g>`;
    case 'diamond': {
      const points = [
        `${fmtNum(cx)},${fmtNum(shape.y)}`,
        `${fmtNum(shape.x + shape.width)},${fmtNum(cy)}`,
        `${fmtNum(cx)},${fmtNum(shape.y + shape.height)}`,
        `${fmtNum(shape.x)},${fmtNum(cy)}`,
      ].join(' ');
      return `<g data-shape-id="${idAttr}"><polygon points="${points}" fill="${fill}" stroke="${stroke}" stroke-width="${strokeWidth}"/>${labelSvg}</g>`;
    }
    case 'text':
      return `<g data-shape-id="${idAttr}"><text x="${fmtNum(shape.x)}" y="${fmtNum(cy)}" fill="${sanitizeSvgColor(shape.fill, '#111827')}" font-size="14" dominant-baseline="central">${escapeSvgText(shape.label ?? '')}</text></g>`;
    case 'sticky': {
      const radius = fmtNum(shape.cornerRadius ?? 8);
      return `<g data-shape-id="${idAttr}"><rect x="${fmtNum(shape.x)}" y="${fmtNum(shape.y)}" width="${fmtNum(shape.width)}" height="${fmtNum(shape.height)}" rx="${radius}" ry="${radius}" fill="${fill}" stroke="${stroke}" stroke-width="${strokeWidth}"/>${labelSvg}</g>`;
    }
    default: {
      const radius = fmtNum(shape.cornerRadius ?? 4);
      return `<g data-shape-id="${idAttr}"><rect x="${fmtNum(shape.x)}" y="${fmtNum(shape.y)}" width="${fmtNum(shape.width)}" height="${fmtNum(shape.height)}" rx="${radius}" ry="${radius}" fill="${fill}" stroke="${stroke}" stroke-width="${strokeWidth}"/>${labelSvg}</g>`;
    }
  }
}

/** Create a defensive in-memory adapter suitable for tests and headless bridges. */
export function createInMemoryCanvasAdapter(
  initial?: Partial<CanvasSceneSnapshot>
): CanvasSceneAdapter {
  let scene = cloneScene({
    shapes: initial?.shapes ?? [],
    connectors: initial?.connectors ?? [],
  });
  return {
    getScene: () => cloneScene(scene),
    setScene: (next) => {
      scene = cloneScene(next);
    },
  };
}

/** Read a defensive snapshot of the current canvas scene. */
export function readScene(adapter: CanvasSceneAdapter): CanvasSceneSnapshot {
  return cloneScene(adapter.getScene());
}

/** Validate and upsert shapes by id, committing atomically to the adapter. */
export function upsertShapes(
  adapter: CanvasSceneAdapter,
  inputs: readonly CanvasShape[]
): UpsertResult {
  const current = readScene(adapter);
  const shapes = [...current.shapes];
  const indexById = new Map(shapes.map((shape, index) => [shape.id, index]));
  const created: string[] = [];
  const updated: string[] = [];

  for (const input of inputs) {
    const valid = validateShape(input);
    const existingIndex = indexById.get(valid.id);
    if (existingIndex === undefined) {
      indexById.set(valid.id, shapes.length);
      shapes.push(valid);
      created.push(valid.id);
    } else {
      shapes[existingIndex] = valid;
      updated.push(valid.id);
    }
  }

  const scene: CanvasSceneSnapshot = {
    shapes,
    connectors: current.connectors,
  };
  adapter.setScene(scene);
  return { scene: cloneScene(scene), created, updated };
}

/** Validate and upsert connectors between existing shapes, committing atomically. */
export function connectShapes(
  adapter: CanvasSceneAdapter,
  inputs: readonly CanvasConnector[]
): UpsertResult {
  const current = readScene(adapter);
  const shapeIds = new Set(current.shapes.map((shape) => shape.id));
  const connectors = [...current.connectors];
  const indexById = new Map(
    connectors.map((connector, index) => [connector.id, index])
  );
  const created: string[] = [];
  const updated: string[] = [];

  for (const input of inputs) {
    const valid = validateConnector(input, shapeIds);
    const existingIndex = indexById.get(valid.id);
    if (existingIndex === undefined) {
      indexById.set(valid.id, connectors.length);
      connectors.push(valid);
      created.push(valid.id);
    } else {
      connectors[existingIndex] = valid;
      updated.push(valid.id);
    }
  }

  const scene: CanvasSceneSnapshot = {
    shapes: current.shapes,
    connectors,
  };
  adapter.setScene(scene);
  return { scene: cloneScene(scene), created, updated };
}

/** Export the current canvas scene as escaped standalone SVG markup. */
export function exportSvg(
  adapter: CanvasSceneAdapter,
  options: ExportSvgOptions = {}
): string {
  const scene = readScene(adapter);
  const padding =
    options.padding !== undefined &&
    Number.isFinite(options.padding) &&
    options.padding >= 0
      ? options.padding
      : 24;

  const shapeById = new Map(scene.shapes.map((shape) => [shape.id, shape]));
  const bounds =
    scene.shapes.length === 0
      ? { minX: 0, minY: 0, width: 320, height: 180 }
      : (() => {
          let minX = Number.POSITIVE_INFINITY;
          let minY = Number.POSITIVE_INFINITY;
          let maxX = Number.NEGATIVE_INFINITY;
          let maxY = Number.NEGATIVE_INFINITY;
          for (const shape of scene.shapes) {
            minX = Math.min(minX, shape.x);
            minY = Math.min(minY, shape.y);
            maxX = Math.max(maxX, shape.x + shape.width);
            maxY = Math.max(maxY, shape.y + shape.height);
          }
          return {
            minX: minX - padding,
            minY: minY - padding,
            width: Math.max(1, maxX - minX + padding * 2),
            height: Math.max(1, maxY - minY + padding * 2),
          };
        })();

  const connectorParts: string[] = [];
  for (const connector of scene.connectors) {
    const fromShape = shapeById.get(connector.fromId);
    const toShape = shapeById.get(connector.toId);
    if (!fromShape || !toShape) continue;
    const from = anchorPoint(fromShape, connector.fromAnchor);
    const to = anchorPoint(toShape, connector.toAnchor);
    const stroke = sanitizeSvgColor(connector.stroke, '#374151');
    const strokeWidth = fmtNum(connector.strokeWidth ?? 1.5);
    const idAttr = escapeSvgText(connector.id);
    const labelSvg = connector.label
      ? `<text x="${fmtNum((from.x + to.x) / 2)}" y="${fmtNum((from.y + to.y) / 2 - 6)}" fill="#374151" font-size="12" text-anchor="middle">${escapeSvgText(connector.label)}</text>`
      : '';
    connectorParts.push(
      `<g data-connector-id="${idAttr}"><line x1="${fmtNum(from.x)}" y1="${fmtNum(from.y)}" x2="${fmtNum(to.x)}" y2="${fmtNum(to.y)}" stroke="${stroke}" stroke-width="${strokeWidth}" marker-end="url(#canvas-arrow)"/>${labelSvg}</g>`
    );
  }

  const shapeParts = scene.shapes.map(renderShapeSvg);
  const titleSvg = options.title
    ? `<title>${escapeSvgText(options.title)}</title>`
    : '';
  const backgroundRect = options.background
    ? `<rect x="${fmtNum(bounds.minX)}" y="${fmtNum(bounds.minY)}" width="${fmtNum(bounds.width)}" height="${fmtNum(bounds.height)}" fill="${sanitizeSvgColor(options.background, '#ffffff')}"/>`
    : '';

  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${fmtNum(bounds.minX)} ${fmtNum(bounds.minY)} ${fmtNum(bounds.width)} ${fmtNum(bounds.height)}" width="${fmtNum(bounds.width)}" height="${fmtNum(bounds.height)}">${titleSvg}<defs><marker id="canvas-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path d="M 0 1 L 10 5 L 0 9 z" fill="#374151"/></marker></defs>${backgroundRect}${connectorParts.join('')}${shapeParts.join('')}</svg>`;
}

/** Convenience wrapper binding the four bridge operations to one adapter. */
export function createAgentCanvasBridge(adapter: CanvasSceneAdapter) {
  return {
    readScene: () => readScene(adapter),
    upsertShapes: (inputs: readonly CanvasShape[]) =>
      upsertShapes(adapter, inputs),
    connectShapes: (inputs: readonly CanvasConnector[]) =>
      connectShapes(adapter, inputs),
    exportSvg: (options?: ExportSvgOptions) => exportSvg(adapter, options),
  };
}
