# Desktop startup relocation

L2, based on local ref beddab47874580f81b70664d37dd92d0a626d428.
Map backend/tauri/src/lib.rs, cmds/relocate, utils/init/relocation and
adapters/legacy_config_dir directly. Map nyanpasu-paths/registry and
nyanpasu-crash-reporter to chimera equivalents. Retain the pinned external
nyanpasu-slint library and font fixture names. Only wire the relocation
window here. Existing panic handling, main and legacy UI, RPC, scheduling,
agent and on-disk formats remain unchanged.

The primary alone checks for pending work before opening stores. After the
child exits, even without a result, discover both paths again. Keep the old
endpoint until claiming the new one and taking over queued launches.
Handed-off launches exit successfully. Install the final roots only once.

## Desktop boundaries

- A missing primary after handover stops startup, matching the initial
  ownership requirement. Keep non-destructive directory creation and the
  existing common base directory check immediately after handover.
- Keep E2E isolated. The hidden command checks the parent's result path and
  both resolved roots to reject accidental standalone invocations and changed
  inputs. Inherited environment values are a consistency check, not an
  authentication mechanism. A per-run temporary log avoids collisions between
  installations and is removed with the result when the child finishes.
- Retain the Windows registry setter while legacy callers exist. The child
  clears the old value through the upstream port. Revisit these differences
  when upstream has equivalent ownership, isolation and compatibility rules.

## Evidence and rollback

Run from backend with temporary config, data and temp roots.

```sh
cargo test --offline --locked -p chimera -p chimera-migration -p chimera-single-instance -p chimera-crash-reporter --lib -- cmds::relocate::tests utils::init::relocation::tests launches_queued_at_a_replaced_endpoint_are_received_first window_renders_in_both_schemes_and_scales moving_both_switches_them_in_one_commit a_launch_after_the_commit_only_deletes_the_originals cmds::tests
```

Covers child fixtures, temporary file moves, cleanup, queue order and headless
Slint rendering. No real desktop restart, user directories, host service,
Windows registry or network mutations. Revert the patch before deployment to
disable automatic execution. After a move, retain the location file and both
roots until the active data and any pending cleanup are verified. A code
revert does not move user data back.
