import {
  animate as animeAnimate,
  stagger as animeStagger,
  createDrawable,
} from 'animejs';
import { animate as motionAnimate } from 'motion';

function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || !window.matchMedia) return true;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

function supportsWebAnimations(): boolean {
  return (
    typeof Element !== 'undefined' &&
    typeof Element.prototype.animate === 'function'
  );
}

/**
 * Approved Concept 3 ("Kinetic Type") entrance choreography for the start screen:
 * - Eye tile: crisp Motion spring settle
 * - "Welcome to Rox": editorial word mask-up + subtle letter-spacing settle (Anime.js)
 * - Two-line manifesto: staggered reveal (Anime.js)
 * - Primary arrow pill: spring entrance + SVG stroke draw (Anime.js)
 */
export function animateKineticEntry(targets: {
  eye?: HTMLElement;
  titleWords?: NodeListOf<HTMLElement> | HTMLElement[];
  titleContainer?: HTMLElement;
  taglineLines?: NodeListOf<HTMLElement> | HTMLElement[];
  primaryButton?: HTMLElement;
}): () => void {
  if (prefersReducedMotion() || !supportsWebAnimations()) {
    return () => {};
  }

  const cleanups: (() => void)[] = [];

  if (targets.eye) {
    try {
      const ctrl = motionAnimate(
        targets.eye,
        { y: [36, 0], opacity: [0, 1], scale: [0.92, 1] },
        { type: 'spring', stiffness: 300, damping: 26 }
      );
      cleanups.push(() => ctrl.stop());
    } catch {
      // Non-fatal in constrained renderers
    }
  }

  const words = targets.titleWords ? Array.from(targets.titleWords) : [];
  if (words.length > 0) {
    try {
      const anim = animeAnimate(words, {
        opacity: [0, 1],
        translateY: ['115%', '0%'],
        duration: 540,
        delay: animeStagger(65, { start: 80 }),
        ease: 'outQuart',
      });
      cleanups.push(() => anim.pause());
    } catch {
      // Non-fatal
    }
  }

  if (targets.titleContainer) {
    try {
      const anim = animeAnimate(targets.titleContainer, {
        letterSpacing: ['0.03em', '-0.02em'],
        duration: 600,
        delay: 80,
        ease: 'outQuart',
      });
      cleanups.push(() => anim.pause());
    } catch {
      // Non-fatal
    }
  }

  const lines = targets.taglineLines ? Array.from(targets.taglineLines) : [];
  if (lines.length > 0) {
    try {
      const anim = animeAnimate(lines, {
        opacity: [0, 1],
        translateY: [12, 0],
        duration: 460,
        delay: animeStagger(110, { start: 260 }),
        ease: 'outQuart',
      });
      cleanups.push(() => anim.pause());
    } catch {
      // Non-fatal
    }
  }

  if (targets.primaryButton) {
    const button = targets.primaryButton;
    const targetOpacity =
      button instanceof HTMLButtonElement && button.disabled ? 0.4 : 1;
    let stopped = false;
    try {
      const ctrl = motionAnimate(
        button,
        { opacity: [0, targetOpacity], y: [16, 0] },
        { delay: 0.34, type: 'spring', stiffness: 340, damping: 26 }
      );
      void Promise.resolve(ctrl.finished).then(
        () => {
          if (stopped) return;
          button.style.removeProperty('opacity');
          button.style.removeProperty('transform');
        },
        () => {}
      );
      cleanups.push(() => {
        stopped = true;
        ctrl.stop();
      });
    } catch {
      // Non-fatal
    }

    const timer = window.setTimeout(() => {
      const paths = targets.primaryButton?.querySelectorAll('svg path');
      if (!paths || paths.length === 0) return;
      try {
        const drawables = createDrawable(paths);
        animeAnimate(drawables, {
          draw: ['0 0', '0 1'],
          duration: 460,
          delay: animeStagger(80),
          ease: 'outQuad',
        });
      } catch {
        // Fallback: SVG stays visible as rendered
      }
    }, 380);
    cleanups.push(() => window.clearTimeout(timer));
  }

  return () => {
    for (const stop of cleanups) stop();
  };
}

/** Tactile spring shake for validation errors or empty submissions. */
export function animateInputShake(el: HTMLElement | undefined) {
  if (!el || prefersReducedMotion() || !supportsWebAnimations()) return;
  try {
    motionAnimate(el, { x: [0, -7, 7, -4, 4, 0] }, { duration: 0.34 });
  } catch {
    // Non-fatal
  }
}

/** Smooth emerald gradient wave sweep + SVG checkmark draw on confirmation. */
export function animateConfirmWave(
  waveEl: HTMLElement | undefined,
  checkSvg: SVGSVGElement | undefined
) {
  if (prefersReducedMotion() || !supportsWebAnimations()) {
    if (waveEl) waveEl.style.transform = 'scaleX(1)';
    return;
  }
  if (waveEl) {
    try {
      motionAnimate(
        waveEl,
        { scaleX: [0, 1] },
        { duration: 0.42, ease: [0.22, 1, 0.36, 1] }
      );
    } catch {
      waveEl.style.transform = 'scaleX(1)';
    }
  }
  if (checkSvg) {
    const paths = checkSvg.querySelectorAll('path');
    if (paths.length > 0) {
      try {
        const drawables = createDrawable(paths);
        animeAnimate(drawables, {
          draw: ['0 0', '0 1'],
          duration: 360,
          delay: 120,
          ease: 'outQuad',
        });
      } catch {
        // Non-fatal
      }
    }
  }
}
