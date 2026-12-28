import { type Material, surface, trackLight } from '@core/identity/finish';
import { reflections } from '@core/identity/material';
import { createEffect, createMemo, onCleanup } from 'solid-js';

/** Closed set of gradient definitions and lenses. No content or URLs from events. */
export function MarkSurface(props: {
  id: string;
  material: Material;
  small?: boolean;
  size?: number;
  still?: boolean;
}) {
  let node!: SVGSVGElement;
  const layer = createMemo(() =>
    surface(props.id, props.material, props.small)
  );
  createEffect(() => {
    layer();
    const host = node.ownerSVGElement;
    if (
      !host ||
      props.small ||
      props.material === 'titanium' ||
      props.still ||
      !reflections()
    )
      return;
    const dispose = trackLight(host);
    if (dispose) onCleanup(dispose);
  });
  return (
    <svg
      ref={node}
      width={props.size ?? 100}
      height={props.size ?? 100}
      viewBox="0 0 100 100"
      fill="none"
      stroke="none"
      innerHTML={layer()}
    />
  );
}
