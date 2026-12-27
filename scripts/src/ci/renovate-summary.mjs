// Renovate can exit successfully while every open branch is marked pr-edited.
// Only report counts. Raw reports include package metadata and diagnostics.
import { appendFileSync, readFileSync } from 'node:fs';

const { GITHUB_REPOSITORY, GITHUB_STEP_SUMMARY, RENOVATE_REPORT_PATH } =
  process.env;

function summarize() {
  let repository;
  try {
    const report = JSON.parse(readFileSync(RENOVATE_REPORT_PATH, 'utf8'));
    repository = report.repositories[GITHUB_REPOSITORY];
  } catch {
    // A failed run or a change to Renovate's experimental report format.
  }
  const branches = repository?.branches;
  if (
    !Array.isArray(branches) ||
    branches.some((branch) => !branch || typeof branch !== 'object')
  ) {
    console.log(
      '::warning::Renovate report unavailable. Check the scan log and Dependency Dashboard.',
    );
    return;
  }

  const count = (...results) =>
    branches.filter((branch) => results.includes(branch.result)).length;
  const edited = count('pr-edited');
  const errors = count('error');
  const limited = count(
    'branch-limit-reached',
    'pr-limit-reached',
    'commit-per-run-limit-reached',
    'commit-hourly-limit-reached',
  );
  appendFileSync(
    GITHUB_STEP_SUMMARY,
    [
      '## Renovate',
      '',
      '| Reported branches | Edited and blocked | Rate limited | Errors |',
      '| ---: | ---: | ---: | ---: |',
      `| ${branches.length} | ${edited} | ${limited} | ${errors} |`,
      '',
    ].join('\n'),
  );
  if (edited || errors) {
    console.log(
      `::warning::Edited branches blocked = ${edited}, update errors = ${errors}. Review the Dependency Dashboard and preserve changes before requesting a rebase.`,
    );
  }
}

summarize();
