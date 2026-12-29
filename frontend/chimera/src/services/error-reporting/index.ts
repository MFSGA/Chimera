import { commands, detectRuntime, type RpcClient } from '@chimera/interface';
import { installErrorReporting } from './install';
import { createReporter, type Reporter } from './reporter';

// Browser sessions wait for `rpc_describe` in `AuthBootstrapGate` to confirm
// `report_frontend_events` is offered before sending batches, avoiding 403/501
// noise under read-only/operator tokens or restricted HTTP hosts (e.g. OpenWrt).
let reporter: Reporter | undefined;

export function setFrontendEventReportingEnabled(
  enabled: boolean,
  reportFrontendEvents: RpcClient['reportFrontendEvents'] = commands.reportFrontendEvents,
) {
  // The browser owns one RPC client per principal. Never carry its pending batch
  // or deduplication window into a different session.
  reporter?.dispose();
  reporter = undefined;
  if (!enabled) return;

  const current: Reporter = createReporter({
    send: async (batch) => {
      if (reporter !== current) return;
      await reportFrontendEvents(batch);
    },
    now: Date.now,
    route: () => window.location.pathname,
    schedule: (callback, ms) => {
      const id = setTimeout(callback, ms);
      return () => clearTimeout(id);
    },
  });
  reporter = current;
}

setFrontendEventReportingEnabled(
  detectRuntime().platform.surface === 'desktop',
);

const reporting = installErrorReporting({
  capture: (draft) => reporter?.capture(draft),
  flush: () => reporter?.flush(),
  dispose: () => setFrontendEventReportingEnabled(false),
});

export const reactRootErrorOptions = reporting.rootOptions;

if (import.meta.hot) {
  import.meta.hot.dispose(() => reporting.uninstall());
}
