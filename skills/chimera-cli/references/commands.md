# Command reference

Every command accepts the global flags `--json`, `--context <name>`,
`--transport <auto|socket|http>` and `--config <file>`.

| Command                                                     | Scope            | Effect                                     |
| ----------------------------------------------------------- | ---------------- | ------------------------------------------ |
| `chimera-cli status`                                        | `read`           | Core status                                |
| `chimera-cli core version`                                  | `read`           | Version the running core reports           |
| `chimera-cli core restart`                                  | `system`         | Restarts the core and drops connections    |
| `chimera-cli core switch <core>`                            | `system`         | Switches the core and restarts it          |
| `chimera-cli mode get`                                      | `read`           | Core configuration, including the mode     |
| `chimera-cli mode set <rule\|global\|direct>`               | `proxy`          | Changes the proxy mode                     |
| `chimera-cli proxy groups`                                  | `read`           | Proxy groups and selections                |
| `chimera-cli proxy select <group> <proxy>`                  | `proxy`          | Selects a proxy in a group                 |
| `chimera-cli proxy test <name>`                             | `proxy`          | Latency test of one proxy                  |
| `chimera-cli proxy test <group> --group`                    | `proxy`          | Latency test of every proxy in a group     |
| `chimera-cli profile list`                                  | `read`           | Profiles and the active one                |
| `chimera-cli profile use <id>`                              | `profile`        | Activates a profile                        |
| `chimera-cli profile update <id>`                           | `profile`        | Refreshes a remote profile                 |
| `chimera-cli profile import <url> --name <name>`            | `profile`        | Imports a subscription                     |
| `chimera-cli profile show <id>`                             | `sensitive_read` | Profile file, which may hold credentials   |
| `chimera-cli sysproxy status`                               | `read`           | Operating system proxy                     |
| `chimera-cli sysproxy on`                                   | `system`         | Turns the system proxy on                  |
| `chimera-cli tun status`                                    | `read`           | Clash settings, including TUN              |
| `chimera-cli tun off`                                       | `system`         | Turns TUN mode off                         |
| `chimera-cli conn list`                                     | `read`           | Connections                                |
| `chimera-cli conn close <id>`                               | `proxy`          | Closes one connection                      |
| `chimera-cli logs tail --level <level> --limit 50`          | `sensitive_read` | Latest core log rows                       |
| `chimera-cli traffic`                                       | `read`           | Traffic summary                            |
| `chimera-cli config get <path>`                             | `read`           | Application settings, or one dotted path   |
| `chimera-cli config patch '<json object>'`                  | `settings`       | Patches ordinary settings                  |
| `chimera-cli methods`                                       | none             | What this caller may call (`rpc_describe`) |
| `chimera-cli call <method> '<json object>'`                 | per method       | Raw call of any allowed command            |
| `chimera-cli completion bash`                               | none             | Shell completion script                    |
| `chimera-cli install --check`                               | none             | Reports CLI availability on PATH           |
| `chimera-cli skill status`                                  | none             | Reports the skill state for each agent     |
| `chimera-cli skill path`                                    | none             | Folder that holds this skill               |
| `chimera-cli skill install --agent <claude\|codex\|agents>` | none             | Links the skill into an agent's folder     |

Use `--json` for status and installation reports. A skill install creates a link
(a junction on Windows) or refreshes a managed fallback copy. If a link points
elsewhere, confirm the replacement with the user before adding `--force`.
A conflicting unmanaged directory must be left alone.

A scope the caller lacks ends in exit code 4 before anything is sent. A method the
target does not expose ends in exit code 5.

The `remote` commands, such as `chimera-cli remote status`, administer remote access
(the HTTP server, the local socket, tokens and sessions) and work only over the local
socket. They are not part of this skill: run them only when the user asks for one by
name.
