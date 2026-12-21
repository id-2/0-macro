import { Card } from '@ui';
import { ErrorBoundary, type JSX, type ParentProps, Suspense } from 'solid-js';

export type ExtensionBoundaryProps = ParentProps<{
  /** Package name, already translated. */
  name: string;
  failedLabel: string;
  onError: (error: unknown) => void;
  fallback?: JSX.Element;
  /**
   * The host's own view of an exclusive place. When given, a throw shows it
   * instead of the failure card, and the error is reported after the render.
   */
  builtin?: () => JSX.Element;
}>;

/**
 * One boundary per rendered contribution: a throwing package shows a quiet
 * card in its own slot and never blanks the surface around it.
 */
export function ExtensionBoundary(props: ExtensionBoundaryProps) {
  return (
    <ErrorBoundary
      fallback={(error) => {
        const builtin = props.builtin;
        if (builtin) {
          // No store write inside the render that switches to the built-in view.
          queueMicrotask(() => props.onError(error));
          return builtin();
        }
        props.onError(error);
        return (
          <Card variant="filled" depth={3}>
            <Card.Body>
              <p class="text-sm text-ink-muted" data-extension-failed>
                {props.failedLabel}: {props.name}
              </p>
            </Card.Body>
          </Card>
        );
      }}
    >
      <Suspense fallback={props.fallback}>{props.children}</Suspense>
    </ErrorBoundary>
  );
}
