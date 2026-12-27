import { appendFileSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { basename, join } from 'node:path';
import { e2eSuites } from './spec-suites.ts';

const registered = new Set(
  Object.values(e2eSuites)
    .flat()
    .map((file) => basename(file)),
);

function failedSpecs(directory: string) {
  const files = new Set<string>();
  let incomplete = false;
  try {
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      if (!entry.name.endsWith('.failed-spec.json')) continue;
      const path = join(directory, entry.name);
      try {
        if (entry.isFile() && statSync(path).size <= 4096) {
          const record = JSON.parse(readFileSync(path, 'utf8'));
          if (registered.has(record?.spec)) {
            files.add(record.spec);
            continue;
          }
        }
        incomplete = true;
      } catch {
        incomplete = true;
      }
    }
  } catch {
    incomplete = true;
  }
  return { files: [...files].sort(), incomplete };
}

const outcomes = new Set(['success', 'failure', 'cancelled', 'skipped']);

function stageTable(env: NodeJS.ProcessEnv) {
  const suite = env.E2E_SUITE ?? '';
  const primary = Object.hasOwn(e2eSuites, suite) ? suite : 'unknown';
  const stages = [
    ['Install Deno', env.E2E_DENO],
    ['Rust cache', env.E2E_CACHE],
    ['Install dependencies', env.E2E_DEPENDENCIES],
    ['Runtime pin', env.E2E_RUNTIME],
    ['Harness unit tests', env.E2E_UNIT],
    ['Harness typecheck', env.E2E_TYPECHECK],
    ['Sidecars and resources', env.E2E_RESOURCES],
    ['Desktop build', env.E2E_BUILD],
    ['Primary · ' + primary, env.E2E_PRIMARY],
    ['Isolated · subscription-onboarding', env.E2E_ONBOARDING],
    ['Isolated · profile-auto-update-main', env.E2E_AUTO_UPDATE],
    ['Controller fallback', env.E2E_FALLBACK],
    ['Upload diagnostics', env.E2E_UPLOAD],
  ];
  const lines = ['| Stage | Outcome |', '| --- | --- |'];
  for (const [name, status] of stages) {
    const outcome = status && outcomes.has(status) ? status : 'unknown';
    lines.push('| ' + name + ' | ' + outcome + ' |');
  }
  return lines;
}

export function ciSummary(env: NodeJS.ProcessEnv) {
  const lines = ['## Tauri E2E', '', ...stageTable(env)];
  const url = env.E2E_ARTIFACT_URL ?? '';
  const valid =
    /^https:\/\/github\.com\/[\w.-]+\/[\w.-]+\/actions\/runs\/\d+\/artifacts\/\d+$/.test(
      url,
    );
  lines.push(
    '',
    valid
      ? '[Download diagnostics](' + url + ')'
      : 'No diagnostics link available.',
  );
  const suites = [
    env.E2E_PRIMARY,
    env.E2E_ONBOARDING,
    env.E2E_AUTO_UPDATE,
    env.E2E_FALLBACK,
  ];
  if (suites.includes('failure')) {
    const { files, incomplete } = failedSpecs(
      env.CHIMERA_E2E_ARTIFACT_DIR ?? '',
    );
    lines.push('', '### Failed specs reported by workers', '');
    for (const file of files) lines.push('- ' + file);
    if (incomplete || !files.length) {
      lines.push(
        'Worker evidence missing or incomplete. Check the failed step logs.',
      );
    }
  }
  return lines.join('\n') + '\n';
}

if (import.meta.main) {
  const summary = process.env.GITHUB_STEP_SUMMARY;
  if (!summary) throw new Error('Missing GitHub step summary destination.');
  appendFileSync(summary, ciSummary(process.env));
}
