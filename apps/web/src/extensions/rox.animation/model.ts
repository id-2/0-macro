// Data model, strict validator, and zero-CDN HTML exporter for `rox.animation`.
export type SceneTone = 'neutral' | 'accent' | 'success' | 'warning' | 'danger';

export interface SceneNode {
  readonly id: string;
  readonly label: string;
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly tone: SceneTone;
}

export interface SceneEdge {
  readonly id: string;
  readonly from: string;
  readonly to: string;
  readonly label?: string;
}

export interface SceneStep {
  readonly id: string;
  readonly title: string;
  readonly caption: string;
  readonly activeNodeIds: readonly string[];
  readonly activeEdgeIds: readonly string[];
}

export interface SceneDocument {
  readonly version: 1;
  readonly title: string;
  readonly width: number;
  readonly height: number;
  readonly nodes: readonly SceneNode[];
  readonly edges: readonly SceneEdge[];
  readonly steps: readonly SceneStep[];
}

export interface SceneValidationError {
  readonly path: string;
  readonly message: string;
}

export type SceneValidationResult =
  | { readonly ok: true; readonly scene: SceneDocument }
  | { readonly ok: false; readonly errors: readonly SceneValidationError[] };

export const MAX_SCENE_BYTES = 65536;
export const MAX_NODES = 64;
export const MAX_EDGES = 128;
export const MAX_STEPS = 32;

const SAFE_ID_RE = /^[a-zA-Z0-9_-]{1,64}$/;
const VALID_TONES = new Set<SceneTone>([
  'neutral',
  'accent',
  'success',
  'warning',
  'danger',
]);

export const DEFAULT_SCENE_DOCUMENT: SceneDocument = {
  version: 1,
  title: 'Request Flow',
  width: 640,
  height: 240,
  nodes: [
    {
      id: 'client',
      label: 'Client',
      x: 40,
      y: 88,
      width: 120,
      height: 56,
      tone: 'neutral',
    },
    {
      id: 'api',
      label: 'API Gateway',
      x: 260,
      y: 88,
      width: 132,
      height: 56,
      tone: 'accent',
    },
    {
      id: 'store',
      label: 'Storage',
      x: 492,
      y: 88,
      width: 112,
      height: 56,
      tone: 'success',
    },
  ],
  edges: [
    { id: 'e-req', from: 'client', to: 'api', label: 'request' },
    { id: 'e-read', from: 'api', to: 'store', label: 'query' },
  ],
  steps: [
    {
      id: 's1',
      title: 'Send request',
      caption: 'Client submits a validated request to the gateway.',
      activeNodeIds: ['client'],
      activeEdgeIds: [],
    },
    {
      id: 's2',
      title: 'Authorize and route',
      caption: 'Gateway verifies permissions and forwards the query.',
      activeNodeIds: ['api'],
      activeEdgeIds: ['e-req'],
    },
    {
      id: 's3',
      title: 'Read state',
      caption: 'Storage returns the requested projection.',
      activeNodeIds: ['store'],
      activeEdgeIds: ['e-read'],
    },
  ],
};

export const DEFAULT_SCENE_JSON = JSON.stringify(
  DEFAULT_SCENE_DOCUMENT,
  null,
  2
);

function hasControlChars(value: string): boolean {
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code < 0x20 || code === 0x7f) return true;
  }
  return false;
}

export function validateScenePath(raw: string | undefined): string | null {
  if (!raw) return null;
  const trimmed = raw.trim();
  if (trimmed.length === 0 || trimmed.length > 256) return null;
  if (hasControlChars(trimmed)) return null;
  if (
    trimmed.startsWith('/') ||
    trimmed.startsWith('\\') ||
    trimmed.includes('\\') ||
    trimmed.includes('..') ||
    trimmed.includes('?') ||
    trimmed.includes('#') ||
    trimmed.includes(':')
  ) {
    return null;
  }
  if (!trimmed.toLowerCase().endsWith('.scene.json')) return null;
  return trimmed;
}

export function clampSceneHeight(raw: string | undefined): number {
  if (!raw) return 400;
  const parsed = Number.parseInt(raw, 10);
  if (!Number.isFinite(parsed)) return 400;
  return Math.max(200, Math.min(960, parsed));
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isFiniteInRange(
  value: unknown,
  min: number,
  max: number
): value is number {
  return (
    typeof value === 'number' &&
    Number.isFinite(value) &&
    value >= min &&
    value <= max
  );
}

export function validateSceneJson(raw: string): SceneValidationResult {
  const bytes = new TextEncoder().encode(raw).length;
  if (bytes === 0 || bytes > MAX_SCENE_BYTES) {
    return {
      ok: false,
      errors: [
        {
          path: '$',
          message: `Scene JSON must be between 1 and ${MAX_SCENE_BYTES} bytes.`,
        },
      ],
    };
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return {
      ok: false,
      errors: [{ path: '$', message: 'Invalid JSON syntax.' }],
    };
  }
  if (!isPlainObject(parsed)) {
    return {
      ok: false,
      errors: [{ path: '$', message: 'Scene root must be a JSON object.' }],
    };
  }

  const errors: SceneValidationError[] = [];
  if (parsed.version !== 1) {
    errors.push({ path: 'version', message: 'Expected version 1.' });
  }
  const title = typeof parsed.title === 'string' ? parsed.title.trim() : '';
  if (title.length === 0 || title.length > 160 || hasControlChars(title)) {
    errors.push({
      path: 'title',
      message: 'Title must be 1 to 160 printable characters.',
    });
  }

  const width = parsed.width === undefined ? 640 : Number(parsed.width);
  const height = parsed.height === undefined ? 360 : Number(parsed.height);
  if (!isFiniteInRange(width, 160, 2400)) {
    errors.push({ path: 'width', message: 'Width must be 160 to 2400.' });
  }
  if (!isFiniteInRange(height, 120, 1600)) {
    errors.push({ path: 'height', message: 'Height must be 120 to 1600.' });
  }

  const nodes: SceneNode[] = [];
  const nodeIds = new Set<string>();
  if (!Array.isArray(parsed.nodes) || parsed.nodes.length === 0) {
    errors.push({ path: 'nodes', message: 'Provide at least 1 node.' });
  } else if (parsed.nodes.length > MAX_NODES) {
    errors.push({
      path: 'nodes',
      message: `At most ${MAX_NODES} nodes are allowed.`,
    });
  } else {
    parsed.nodes.forEach((rawNode, index) => {
      const path = `nodes[${index}]`;
      if (!isPlainObject(rawNode)) {
        errors.push({ path, message: 'Node must be an object.' });
        return;
      }
      const id = typeof rawNode.id === 'string' ? rawNode.id : '';
      if (!SAFE_ID_RE.test(id)) {
        errors.push({ path: `${path}.id`, message: 'Invalid node id.' });
      } else if (nodeIds.has(id)) {
        errors.push({ path: `${path}.id`, message: 'Duplicate node id.' });
      } else {
        nodeIds.add(id);
      }
      const label =
        typeof rawNode.label === 'string' ? rawNode.label.trim() : '';
      if (label.length === 0 || label.length > 120 || hasControlChars(label)) {
        errors.push({ path: `${path}.label`, message: 'Invalid node label.' });
      }
      const x = rawNode.x;
      const y = rawNode.y;
      if (!isFiniteInRange(x, -10000, 10000)) {
        errors.push({ path: `${path}.x`, message: 'Invalid node x.' });
      }
      if (!isFiniteInRange(y, -10000, 10000)) {
        errors.push({ path: `${path}.y`, message: 'Invalid node y.' });
      }
      const nw = rawNode.width === undefined ? 120 : rawNode.width;
      const nh = rawNode.height === undefined ? 52 : rawNode.height;
      if (!isFiniteInRange(nw, 24, 800)) {
        errors.push({ path: `${path}.width`, message: 'Invalid node width.' });
      }
      if (!isFiniteInRange(nh, 20, 400)) {
        errors.push({
          path: `${path}.height`,
          message: 'Invalid node height.',
        });
      }
      const toneCandidate =
        rawNode.tone === undefined ? 'neutral' : String(rawNode.tone);
      const tone: SceneTone = VALID_TONES.has(toneCandidate as SceneTone)
        ? (toneCandidate as SceneTone)
        : 'neutral';
      if (
        rawNode.tone !== undefined &&
        !VALID_TONES.has(toneCandidate as SceneTone)
      ) {
        errors.push({ path: `${path}.tone`, message: 'Invalid node tone.' });
      }
      if (
        SAFE_ID_RE.test(id) &&
        label.length > 0 &&
        isFiniteInRange(x, -10000, 10000) &&
        isFiniteInRange(y, -10000, 10000) &&
        isFiniteInRange(nw, 24, 800) &&
        isFiniteInRange(nh, 20, 400)
      ) {
        nodes.push({ id, label, x, y, width: nw, height: nh, tone });
      }
    });
  }

  const edges: SceneEdge[] = [];
  const edgeIds = new Set<string>();
  const rawEdges = parsed.edges === undefined ? [] : parsed.edges;
  if (!Array.isArray(rawEdges)) {
    errors.push({ path: 'edges', message: 'Edges must be an array.' });
  } else if (rawEdges.length > MAX_EDGES) {
    errors.push({
      path: 'edges',
      message: `At most ${MAX_EDGES} edges are allowed.`,
    });
  } else {
    rawEdges.forEach((rawEdge, index) => {
      const path = `edges[${index}]`;
      if (!isPlainObject(rawEdge)) {
        errors.push({ path, message: 'Edge must be an object.' });
        return;
      }
      const id = typeof rawEdge.id === 'string' ? rawEdge.id : '';
      if (!SAFE_ID_RE.test(id)) {
        errors.push({ path: `${path}.id`, message: 'Invalid edge id.' });
      } else if (edgeIds.has(id)) {
        errors.push({ path: `${path}.id`, message: 'Duplicate edge id.' });
      } else {
        edgeIds.add(id);
      }
      const from = typeof rawEdge.from === 'string' ? rawEdge.from : '';
      const to = typeof rawEdge.to === 'string' ? rawEdge.to : '';
      if (!nodeIds.has(from)) {
        errors.push({ path: `${path}.from`, message: 'Unknown source node.' });
      }
      if (!nodeIds.has(to)) {
        errors.push({ path: `${path}.to`, message: 'Unknown target node.' });
      }
      const label =
        typeof rawEdge.label === 'string' ? rawEdge.label.trim() : undefined;
      if (label && (label.length > 80 || hasControlChars(label))) {
        errors.push({ path: `${path}.label`, message: 'Invalid edge label.' });
      }
      if (SAFE_ID_RE.test(id) && nodeIds.has(from) && nodeIds.has(to)) {
        edges.push({ id, from, to, label });
      }
    });
  }

  const steps: SceneStep[] = [];
  const stepIds = new Set<string>();
  if (!Array.isArray(parsed.steps) || parsed.steps.length === 0) {
    errors.push({ path: 'steps', message: 'Provide at least 1 step.' });
  } else if (parsed.steps.length > MAX_STEPS) {
    errors.push({
      path: 'steps',
      message: `At most ${MAX_STEPS} steps are allowed.`,
    });
  } else {
    parsed.steps.forEach((rawStep, index) => {
      const path = `steps[${index}]`;
      if (!isPlainObject(rawStep)) {
        errors.push({ path, message: 'Step must be an object.' });
        return;
      }
      const id = typeof rawStep.id === 'string' ? rawStep.id : '';
      if (!SAFE_ID_RE.test(id)) {
        errors.push({ path: `${path}.id`, message: 'Invalid step id.' });
      } else if (stepIds.has(id)) {
        errors.push({ path: `${path}.id`, message: 'Duplicate step id.' });
      } else {
        stepIds.add(id);
      }
      const stepTitle =
        typeof rawStep.title === 'string' ? rawStep.title.trim() : '';
      const caption =
        typeof rawStep.caption === 'string' ? rawStep.caption.trim() : '';
      if (
        stepTitle.length === 0 ||
        stepTitle.length > 120 ||
        hasControlChars(stepTitle)
      ) {
        errors.push({ path: `${path}.title`, message: 'Invalid step title.' });
      }
      if (caption.length > 600 || hasControlChars(caption)) {
        errors.push({
          path: `${path}.caption`,
          message: 'Invalid step caption.',
        });
      }
      const activeNodeIds: string[] = [];
      if (Array.isArray(rawStep.activeNodeIds)) {
        for (const nid of rawStep.activeNodeIds) {
          if (typeof nid === 'string' && nodeIds.has(nid)) {
            activeNodeIds.push(nid);
          } else {
            errors.push({
              path: `${path}.activeNodeIds`,
              message: 'Step references unknown node id.',
            });
          }
        }
      }
      const activeEdgeIds: string[] = [];
      if (Array.isArray(rawStep.activeEdgeIds)) {
        for (const eid of rawStep.activeEdgeIds) {
          if (typeof eid === 'string' && edgeIds.has(eid)) {
            activeEdgeIds.push(eid);
          } else {
            errors.push({
              path: `${path}.activeEdgeIds`,
              message: 'Step references unknown edge id.',
            });
          }
        }
      }
      if (SAFE_ID_RE.test(id) && stepTitle.length > 0) {
        steps.push({
          id,
          title: stepTitle,
          caption,
          activeNodeIds,
          activeEdgeIds,
        });
      }
    });
  }

  if (errors.length > 0) {
    return { ok: false, errors };
  }
  return {
    ok: true,
    scene: {
      version: 1,
      title,
      width: width as number,
      height: height as number,
      nodes,
      edges,
      steps,
    },
  };
}

export function escapeHtml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

export function escapeJsonForScript(json: string): string {
  return json
    .replace(/&/g, '\\u0026')
    .replace(/</g, '\\u003c')
    .replace(/>/g, '\\u003e')
    .replace(/\u2028/g, '\\u2028')
    .replace(/\u2029/g, '\\u2029');
}

export function exportSceneHtml(
  scene: SceneDocument,
  titleOverride?: string
): string {
  const safeTitle = escapeHtml((titleOverride ?? scene.title).trim());
  const payload = escapeJsonForScript(JSON.stringify(scene));
  const csp =
    "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none';";
  return [
    '<!doctype html>',
    '<html lang="en">',
    '<head>',
    '<meta charset="utf-8">',
    `<meta http-equiv="Content-Security-Policy" content="${csp}">`,
    '<meta name="viewport" content="width=device-width, initial-scale=1">',
    `<title>${safeTitle}</title>`,
    '<style>',
    'body{margin:0;padding:24px;font-family:system-ui,sans-serif;background:#111318;color:#f3f4f6;}',
    '.frame{max-width:960px;margin:0 auto;border:1px solid #2c313c;border-radius:12px;padding:16px;background:#181b22;}',
    'svg{width:100%;height:auto;display:block;border-radius:8px;background:#111318;border:1px solid #2c313c;}',
    '.controls{display:flex;gap:8px;align-items:center;margin-top:12px;}',
    'button{border:1px solid #3c4252;background:#232834;color:#f3f4f6;border-radius:8px;padding:6px 12px;}',
    '.caption{margin-top:12px;font-size:14px;color:#cbd5e1;}',
    '</style>',
    '</head>',
    '<body>',
    '<div class="frame">',
    `<h1>${safeTitle}</h1>`,
    `<svg id="stage" viewBox="0 0 ${scene.width} ${scene.height}" role="img" aria-label="${safeTitle}"></svg>`,
    '<div class="controls">',
    '<button id="prev" type="button">Previous</button>',
    '<button id="next" type="button">Next</button>',
    '<span id="counter"></span>',
    '</div>',
    '<p id="caption" class="caption"></p>',
    '</div>',
    `<script type="application/json" id="scene-data">${payload}</script>`,
    '<script>',
    '(function(){',
    'var NS="http://www.w3.org/2000/svg";',
    'var scene=JSON.parse(document.getElementById("scene-data").textContent||"{}");',
    'var stage=document.getElementById("stage");',
    'var counter=document.getElementById("counter");',
    'var caption=document.getElementById("caption");',
    'var idx=0;',
    'function el(tag,attrs,text){var n=document.createElementNS(NS,tag);Object.keys(attrs||{}).forEach(function(k){n.setAttribute(k,String(attrs[k]));});if(text!==undefined)n.textContent=text;return n;}',
    'function render(){while(stage.firstChild)stage.removeChild(stage.firstChild);var step=scene.steps[idx]||{title:"",caption:"",activeNodeIds:[],activeEdgeIds:[]};var byId={};scene.nodes.forEach(function(n){byId[n.id]=n;});scene.edges.forEach(function(e){var a=byId[e.from],b=byId[e.to];if(!a||!b)return;var active=step.activeEdgeIds.indexOf(e.id)>=0;stage.appendChild(el("line",{x1:a.x+a.width/2,y1:a.y+a.height/2,x2:b.x+b.width/2,y2:b.y+b.height/2,stroke:active?"#60a5fa":"#475569","stroke-width":active?3:1.5}));});scene.nodes.forEach(function(n){var active=step.activeNodeIds.indexOf(n.id)>=0;stage.appendChild(el("rect",{x:n.x,y:n.y,width:n.width,height:n.height,rx:8,fill:active?"#1e3a5f":"#1e222b",stroke:active?"#60a5fa":"#475569","stroke-width":active?2.5:1}));stage.appendChild(el("text",{x:n.x+n.width/2,y:n.y+n.height/2+4,fill:"#f3f4f6","font-size":12,"text-anchor":"middle"},n.label));});counter.textContent=(idx+1)+" / "+scene.steps.length;caption.textContent=step.title+": "+step.caption;}',
    'document.getElementById("prev").addEventListener("click",function(){idx=Math.max(0,idx-1);render();});',
    'document.getElementById("next").addEventListener("click",function(){idx=Math.min(scene.steps.length-1,idx+1);render();});',
    'render();',
    '})();',
    '</script>',
    '</body>',
    '</html>',
  ].join('\n');
}
