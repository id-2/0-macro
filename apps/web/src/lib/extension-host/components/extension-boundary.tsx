import { Card } from '@ui';
import { ErrorBoundary, type JSX, type ParentProps, Suspense } from 'solid-js';

export type ExtensionBoundaryProps = ParentProps<{
  /** Package name, already translated. */
  name: string;
  failedLabel: string;
  onError: (error: unknown) => void;
  fallback?: JSX.Element;
}>;

/**
 * One boundary per rendered contribution: a throwing package shows a quiet
 * card in its own slot and never blanks the surface around it.
 */
export function ExtensionBoundary(props: ExtensionBoundaryProps) {
  return (
    <ErrorBoundary
      fallback={(error) => {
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
