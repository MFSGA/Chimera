# Desktop local RPC and CLI

Open Settings → Remote Access and turn on Local socket to enable a Unix socket
or Windows named pipe for the same OS user. Other processes running as that
user may issue commands, including mutations. Turn off Local socket in the
same settings to revoke access. The setting persists across restarts.
HTTP and the local socket are independently disabled by default.

## Try the development instance

In PowerShell, from the repository root, close any existing development
instance before starting the desktop.

```powershell
pnpm prepare:cli --profile dev
pnpm dev:diff
```

Enable Local socket in the development desktop. In another PowerShell window, run the following from the same checkout.

```powershell
cargo build --locked --manifest-path backend/Cargo.toml -p chimera-cli --features verge-dev
$cli = '.\backend\target\debug\chimera-cli.exe'
& $cli --transport socket methods
& $cli --transport socket status
& $cli --transport socket proxy groups
& $cli --transport socket profile list
```

On Linux and macOS start with `pnpm prepare:cli --profile dev && pnpm dev:diff`, then use
the same Cargo command and `./backend/target/debug/chimera-cli --transport socket status`.
Adjust the executable path if Cargo uses a custom target directory.

The CLI's `verge-dev` feature selects `clash-chimera-dev` for default discovery,
matching the desktop. Omit it for a regular desktop. An explicit context,
`CHIMERA_URL` or a saved current context takes precedence over discovery.
Use a clean CLI configuration and unset `CHIMERA_URL` for the examples.
The socket transport flag rejects HTTP targets.

## Scope

Use `methods` to inspect capabilities for the current caller. The desktop
can also serve the browser UI over HTTP or HTTPS when explicitly configured.
Keep authentication required and use HTTPS for LAN access. The CLI installation
action is available only from the desktop.

## Prepare the CLI and completions

Run `pnpm prepare:cli --profile dev` at the repository root for a development
sidecar with `verge-dev`. Omit the profile for the optimized `release-cli`
build. The target-specific binary goes into `backend/tauri/sidecar` and the
Bash, Zsh, Fish and PowerShell scripts go into `backend/tauri/completions`.
Run `pnpm generate:completions --profile dev` for just the scripts. Cross builds
use a host executable for generation. These commands do not install the CLI
or modify your shell configuration.
