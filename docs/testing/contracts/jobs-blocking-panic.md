# Blocking Jobs handler failures

## Boundary

L2 at `32f9194a`, before enabling the desktop fatal hook on workers.
Keep the handler's existing `panicked` failure, child lifetime and
journal contract. Preserve the key for a later retry. Neither application
errors nor execution on the async caller can set a thread-local marker
on a blocking worker.

Map `ref@beddab47874580f81b70664d37dd92d0a626d428` and its
`backend/nyanpasu-runtime@d87da5e0` path
`crates/nyanpasu-jobs/src/job.rs::Job::blocking` to
`backend/chimera-jobs/src/job.rs`. The app's pinned runtime
`9267c866` does not change. Ref maps the join error after the panic.
With the same closure in Chimera the real process hook had already
called fatal cleanup once before the join returned. Apply the existing
`chimera_panics::catch_recoverable` only on the blocking worker while
running the scoped handler. Leave other workers and shutdown errors
alone. Recheck the local guard if ref begins guarding the handler
on its executing thread. No changes to the API, data format, clients,
service, permissions, host settings or workflow. Roll back the desktop
worker hook before removing the guard and its regression check.

## Regression and evidence

`chimera-jobs/tests/panic_policy.rs` is a separate integration binary
for the process-wide hook. It runs with the redb-store feature and
is discovered by the workspace all-features suite. Only the fatal
callback is substituted. The worker, scheduler, channel, shutdown and
temporary journal use the real Jobs implementation with the support
store's faults disabled. Panic once and check the exact outcome, empty
output, durable journal, second invocation and result. Allow five seconds
for each run. Use the existing bounded settle and shutdown helpers.
Open the same temporary store after shutdown and check the first
record again. Keep the Jobs owner outside the exercise task and
always run the bounded drain in a separate task. Drop the reopened
store before explicitly closing the temporary directory. Report both
cleanup results alongside an exercise failure. A temporary copy with
an assertion failure inserted before the first completion check
retained the original error and reported `shutdown Ok(()), directory
cleanup Ok(())`. The copy was removed. A nonzero fatal callback count
fails the unmodified test even if the record is correct. The initial run failed with one callback. It passed
with zero after the change. No native process exit, user data, real
network or desktop UI is exercised.

From `backend`, the blocking case, Jobs tests and combined all-feature
tests passed. The no-default-features check covers the portable tests.
It excludes the redb case.

```sh
cargo test --offline --locked -p chimera-jobs --test panic_policy -- --nocapture
cargo test --offline --locked -p chimera-jobs --tests
cargo test --offline --locked -p chimera-jobs -p chimera-panics --all-features
cargo test --offline --locked -p chimera-jobs --no-default-features --tests
```

Tests used the pinned compiler with the available November Cargo.
Combining its Clippy driver with dependencies built by the December
compiler initially produced E0514. Run this separate check at repository
root with the complete installed nightly-2026-11-23 toolchain and its
own target directory. It passed.

```sh
cargo clippy --manifest-path backend/Cargo.toml --offline --locked -p chimera-jobs --all-features --tests
```
