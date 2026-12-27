import RoxLogo from '@icon/rox-logo.svg';

interface LogoProgressProps {
  level: number;
  total: number;
  class?: string;
}

export function LogoProgress(props: LogoProgressProps) {
  const clipRight = () => {
    const fraction = props.total > 0 ? props.level / props.total : 0;
    const progress = Number.isFinite(fraction)
      ? Math.min(1, Math.max(0, fraction))
      : 0;
    return `${100 - progress * 100}%`;
  };

  return (
    <svg
      viewBox="0 0 24 24"
      class={props.class}
      display="block"
      aria-hidden="true"
    >
      <RoxLogo class="text-edge" />
      <RoxLogo
        class="text-accent motion-safe:transition-[clip-path] motion-safe:duration-300"
        style={{ 'clip-path': `inset(0 ${clipRight()} 0 0)` }}
      />
    </svg>
  );
}
