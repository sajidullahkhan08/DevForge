import { Component, type ErrorInfo, type ReactNode } from 'react';
import { AlertTriangle, RotateCcw } from 'lucide-react';

import { Button } from '@/components/ui/Button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/Card';

interface ErrorBoundaryProps {
  children: ReactNode;
}

interface ErrorBoundaryState {
  error: Error | null;
}

/**
 * Catches render errors in the page tree so a single broken view never leaves
 * the window blank. Reloading restarts the webview and the Rust backend.
 */
export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  state: ErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo): void {
    // Keep the details in the webview console for diagnostics.
    console.error('DevForge UI error', error, info.componentStack);
  }

  private reload = () => {
    window.location.reload();
  };

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;

    return (
      <div
        role="alert"
        className="flex min-h-screen items-center justify-center bg-bg px-6 py-10 text-fg"
      >
        <Card className="w-full max-w-lg">
          <CardHeader>
            <div className="flex items-center gap-2 text-danger">
              <AlertTriangle className="size-5" aria-hidden="true" />
              <CardTitle>Something went wrong</CardTitle>
            </div>
            <CardDescription>
              DevForge hit an unexpected interface error. Your installed tools and project
              files are unaffected.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <pre className="max-h-40 overflow-auto rounded-md border border-border bg-surface-2 p-3 text-xs whitespace-pre-wrap">
              {error.message || String(error)}
            </pre>
            <Button onClick={this.reload}>
              <RotateCcw className="size-4" aria-hidden="true" />
              Reload DevForge
            </Button>
          </CardContent>
        </Card>
      </div>
    );
  }
}
