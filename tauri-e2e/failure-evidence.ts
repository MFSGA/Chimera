import { randomUUID } from 'node:crypto';
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { sanitizeFrontendErrorMessage } from './privacy-safe-error.ts';

type MutableWebDriverOptions = {
  connectionRetryCount?: number;
  connectionRetryTimeout?: number;
};

export async function withBoundedWebDriverRequest<T>(
  operation: () => Promise<T>,
): Promise<T> {
  const options = browser.options as MutableWebDriverOptions;
  const previousTimeout = options.connectionRetryTimeout;
  const previousRetryCount = options.connectionRetryCount;
  options.connectionRetryTimeout = Math.min(previousTimeout ?? 5000, 5000);
  options.connectionRetryCount = 0;
  try {
    return await operation();
  } finally {
    if (previousTimeout === undefined) delete options.connectionRetryTimeout;
    else options.connectionRetryTimeout = previousTimeout;
    if (previousRetryCount === undefined) delete options.connectionRetryCount;
    else options.connectionRetryCount = previousRetryCount;
  }
}

function artifactBase(directory: string, label: string) {
  mkdirSync(directory, { recursive: true });
  const name = label.replace(/[^a-z0-9._-]+/gi, '-').slice(0, 85);
  return path.join(directory, `${name}-${randomUUID()}`);
}

// Launcher hook also covers before/after failures that have no failed test.
export function recordFailedSpecs(directory: string | null, specs: string[]) {
  if (!directory) return;
  for (const file of specs) {
    const spec = path.win32.basename(file);
    if (!/^[a-z0-9_-]+\.e2e\.ts$/i.test(spec)) continue;
    try {
      writeFileSync(
        artifactBase(directory, spec) + '.failed-spec.json',
        JSON.stringify({ spec }),
      );
    } catch {
      console.warn('Could not record the failed E2E spec.');
    }
  }
}

let invalidSession: string | undefined;

function failureDetails(error: unknown) {
  const seen = new Set<unknown>();
  const messages: string[] = [];
  let unavailable = false;
  function collect(value: unknown) {
    if (seen.has(value) || seen.size >= 8) return;
    seen.add(value);
    const text =
      value instanceof Error ? (value.stack ?? String(value)) : String(value);
    if (
      /invalid session id|no such session|session is not active/i.test(text)
    ) {
      unavailable = true;
    }
    messages.push(sanitizeFrontendErrorMessage(text));
    if (!(value instanceof Error)) return;
    if (value.cause !== undefined) collect(value.cause);
    if (value instanceof AggregateError) {
      value.errors.slice(0, 8).forEach(collect);
    }
  }
  collect(error);
  return { unavailable, message: messages.join('\n') };
}

export async function captureFailure(
  directory: string | null | undefined,
  label: string,
  error: unknown,
) {
  if (!directory) return;
  let base: string;
  try {
    base = artifactBase(directory, label);
    const details = failureDetails(error);
    writeFileSync(base + '.error.txt', details.message);
    if (details.unavailable) invalidSession = browser.sessionId;
  } catch {
    console.warn('Could not write E2E failure details.');
    return;
  }
  if (!browser.sessionId || browser.sessionId === invalidSession) return;
  try {
    await withBoundedWebDriverRequest(() =>
      browser.saveScreenshot(`${base}.png`),
    );
  } catch (cause) {
    console.warn('Could not capture the E2E screenshot.');
    if (failureDetails(cause).unavailable) {
      invalidSession = browser.sessionId;
      return;
    }
  }
  if (!browser.sessionId) return;
  try {
    const source = await withBoundedWebDriverRequest(() =>
      browser.getPageSource(),
    );
    writeFileSync(base + '.html', source);
  } catch (cause) {
    console.warn('Could not capture the E2E page source.');
    if (failureDetails(cause).unavailable) invalidSession = browser.sessionId;
  }
}

export function captureFailedTest(
  test: { parent?: string; title?: string },
  _context: unknown,
  result: { passed: boolean; skipped?: boolean; error?: unknown },
  hookName?: string,
) {
  if (!result || result.passed || result.skipped) return;
  return captureFailure(
    process.env.CHIMERA_E2E_ARTIFACT_DIR,
    [hookName ? 'hook-' + hookName : 'after-test', test.parent, test.title]
      .filter(Boolean)
      .join('-'),
    result.error,
  );
}
