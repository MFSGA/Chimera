# Desktop local RPC and CLI

This port follows the local transport in upstream `4b95db25a` and the Chimera
adaptation in `1221latest` (`3d6e92b5`). The desktop starts no listener by
default. Set `CHIMERA_LOCAL_RPC=1` in the desktop process environment at startup
to enable a Unix socket or Windows named pipe for the same OS user. Other
processes running as that user may issue commands, including mutations. Fully
exit the desktop and restart without that variable to disable access.

## Try the development instance

In PowerShell, from the repository root, close any existing development
instance before starting the desktop.

```powershell
$env:CHIMERA_LOCAL_RPC = '1'
pnpm dev:diff
```

In another PowerShell window, run the following from the same checkout.

```powershell
cargo build --locked --manifest-path backend/Cargo.toml -p chimera-cli --features verge-dev
$cli = '.\backend\target\debug\chimera-cli.exe'
& $cli --transport socket methods
& $cli --transport socket status
& $cli --transport socket proxy groups
& $cli --transport socket profile list
```

On Linux and macOS start with `CHIMERA_LOCAL_RPC=1 pnpm dev:diff`, then use
the same Cargo command and `./backend/target/debug/chimera-cli --transport socket status`.
Adjust the executable path if Cargo uses a custom target directory.

The CLI's `verge-dev` feature selects `clash-chimera-dev` for default discovery,
matching the desktop. Omit it for a regular desktop. An explicit context,
`CHIMERA_URL` or a saved current context takes precedence over discovery.
Use a clean CLI configuration and unset `CHIMERA_URL` for the examples.
The socket transport flag rejects HTTP targets.

## Scope

The CLI is built separately. Its help also covers shells with additional
capabilities. Use `methods` to inspect the connected shell. This desktop port
does not expose remote administration, core restart or switching, individual proxy delay
tests or system proxy status through the socket. The client can target an
existing HTTP server explicitly. This change starts no HTTP server and ships
no WebUI. A socket startup failure is logged and leaves the desktop usable.

## Prepare the CLI and completions

Run `pnpm prepare:cli --profile dev` at the repository root for a development
sidecar with `verge-dev`. Omit the profile for the optimized `release-cli`
build. The target-specific binary goes into `backend/tauri/sidecar` and the
Bash, Zsh, Fish and PowerShell scripts go into `backend/tauri/completions`.
Run `pnpm generate:completions --profile dev` for just the scripts. Cross builds
use a host executable for generation. These commands do not install the CLI
or modify your shell configuration.
