import React from 'react';

interface RootErrorBoundaryState {
  hasError: boolean;
  errorMessage: string;
}

/**
 * Safety net preventing Windows WebView2 from ever unmounting into a blank white screen
 * if local persisted JSON or browser storage contains corrupted external data.
 */
export class RootErrorBoundary extends React.Component<
  { children: React.ReactNode },
  RootErrorBoundaryState
> {
  public state: RootErrorBoundaryState = {
    hasError: false,
    errorMessage: '',
  };

  public static getDerivedStateFromError(error: unknown): RootErrorBoundaryState {
    return {
      hasError: true,
      errorMessage: error instanceof Error ? error.message : 'Unexpected UI state error',
    };
  }

  private handleResetAndReload = async () => {
    try {
      window.localStorage.removeItem('ngx_inspector_state_v3');
    } catch {
      // Ignore storage errors
    }

    try {
      const w = window as unknown as {
        __TAURI_INTERNALS__?: {
          invoke?: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
        };
      };
      if (typeof w.__TAURI_INTERNALS__?.invoke === 'function') {
        await w.__TAURI_INTERNALS__.invoke('save_persisted_state', { json: '{}' });
      }
    } catch {
      // Ignore desktop reset fallback errors
    }

    window.location.reload();
  };

  public render() {
    if (!this.state.hasError) {
      return this.props.children;
    }

    return (
      <div className="min-h-screen flex items-center justify-center p-6 bg-[#0d131d] text-slate-100">
        <div className="max-w-md w-full rounded-xl border border-slate-800 bg-slate-900/90 p-6 space-y-4">
          <div className="space-y-1.5">
            <h1 className="font-display text-lg font-bold text-white">
              ngx-inspector Recovered from Stale Profile Data
            </h1>
            <p className="text-xs text-slate-400 leading-relaxed">
              An older or corrupted configuration entry prevented the interface from rendering (
              <code className="font-mono text-slate-300">{this.state.errorMessage}</code>). Resetting
              the local UI state cache will launch cleanly without touching any of your installed
              games.
            </p>
          </div>
          <button
            type="button"
            onClick={() => void this.handleResetAndReload()}
            className="w-full px-4 py-2.5 min-h-[40px] text-xs font-semibold rounded-lg bg-lime-600 hover:bg-lime-500 text-slate-950 transition-colors cursor-pointer"
          >
            Reset Cached App State &amp; Launch Cleanly
          </button>
        </div>
      </div>
    );
  }
}
