import { animate as motionAnimate } from 'motion';

const CONFETTI_COLORS = [
  '#232b35',
  '#10b981',
  '#3b82f6',
  '#60a5fa',
  '#34d399',
  '#94a3b8',
  '#f59e0b',
];

type Particle = {
  x: number;
  y: number;
  vx: number;
  vy: number;
  w: number;
  h: number;
  color: string;
  rot: number;
  vRot: number;
  tilt: number;
  vTilt: number;
  life: number;
  decay: number;
  shape: 'rect' | 'circle';
};

let activeCanvas: HTMLCanvasElement | null = null;
let activeParticles: Particle[] = [];
let activeRaf: number | null = null;

function ensureCanvas(): HTMLCanvasElement | null {
  if (typeof document === 'undefined' || typeof window === 'undefined') {
    return null;
  }
  if (activeCanvas?.isConnected) return activeCanvas;
  const canvas = document.createElement('canvas');
  canvas.setAttribute('aria-hidden', 'true');
  canvas.style.position = 'fixed';
  canvas.style.inset = '0';
  canvas.style.width = '100%';
  canvas.style.height = '100%';
  canvas.style.pointerEvents = 'none';
  canvas.style.zIndex = '2147483500';
  document.body.appendChild(canvas);
  activeCanvas = canvas;
  return canvas;
}

function tick() {
  const canvas = activeCanvas;
  if (!canvas) {
    activeRaf = null;
    return;
  }
  const ctx = canvas.getContext('2d');
  if (!ctx) {
    activeRaf = null;
    return;
  }
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const w = window.innerWidth;
  const h = window.innerHeight;
  if (
    canvas.width !== Math.floor(w * dpr) ||
    canvas.height !== Math.floor(h * dpr)
  ) {
    canvas.width = Math.floor(w * dpr);
    canvas.height = Math.floor(h * dpr);
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);

  for (let i = activeParticles.length - 1; i >= 0; i -= 1) {
    const p = activeParticles[i];
    p.vx *= 0.985;
    p.vy = p.vy * 0.985 + 0.34;
    p.x += p.vx;
    p.y += p.vy;
    p.rot += p.vRot;
    p.tilt += p.vTilt;
    p.life -= p.decay;
    if (p.life <= 0 || p.y > h + 40) {
      activeParticles.splice(i, 1);
      continue;
    }
    ctx.save();
    ctx.globalAlpha = Math.max(0, Math.min(1, p.life * 1.35));
    ctx.translate(p.x, p.y);
    ctx.rotate(p.rot);
    ctx.scale(1, Math.cos(p.tilt));
    ctx.fillStyle = p.color;
    if (p.shape === 'circle') {
      ctx.beginPath();
      ctx.arc(0, 0, p.w * 0.42, 0, Math.PI * 2);
      ctx.fill();
    } else {
      ctx.fillRect(-p.w / 2, -p.h / 2, p.w, p.h);
    }
    ctx.restore();
  }

  if (activeParticles.length > 0) {
    activeRaf = window.requestAnimationFrame(tick);
  } else {
    activeRaf = null;
    canvas.remove();
    activeCanvas = null;
  }
}

/**
 * Motion.dev-style celebratory confetti particle explosion triggered on
 * username & organization confirmation, with spring button feedback.
 */
export function fireOnboardingConfetti(originEl?: HTMLElement | null) {
  if (typeof window === 'undefined') return;
  if (
    window.matchMedia &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  ) {
    return;
  }

  if (originEl && typeof Element.prototype.animate === 'function') {
    try {
      motionAnimate(
        originEl,
        { scale: [1, 0.96, 1.03, 1] },
        { type: 'spring', stiffness: 520, damping: 20 }
      );
    } catch {
      // Non-fatal in JSDOM
    }
  }

  const canvas = ensureCanvas();
  if (!canvas || !canvas.getContext('2d')) return;

  const rect = originEl
    ? originEl.getBoundingClientRect()
    : {
        left: window.innerWidth / 2,
        top: window.innerHeight * 0.56,
        width: 0,
        height: 0,
      };
  const ox = rect.left + rect.width / 2;
  const oy = rect.top + rect.height / 2;

  for (let i = 0; i < 84; i += 1) {
    const angle = -Math.PI / 2 + (Math.random() - 0.5) * Math.PI * 1.15;
    const speed = 6 + Math.random() * 13;
    activeParticles.push({
      x: ox + (Math.random() - 0.5) * 44,
      y: oy + (Math.random() - 0.5) * 10,
      vx: Math.cos(angle) * speed,
      vy: Math.sin(angle) * speed - 2.5,
      w: 5 + Math.random() * 6,
      h: 3 + Math.random() * 5,
      color:
        CONFETTI_COLORS[Math.floor(Math.random() * CONFETTI_COLORS.length)],
      rot: Math.random() * Math.PI * 2,
      vRot: (Math.random() - 0.5) * 0.28,
      tilt: Math.random() * Math.PI,
      vTilt: 0.08 + Math.random() * 0.14,
      life: 1,
      decay: 0.0085 + Math.random() * 0.006,
      shape: Math.random() > 0.25 ? 'rect' : 'circle',
    });
  }

  if (activeRaf === null) {
    activeRaf = window.requestAnimationFrame(tick);
  }
}
