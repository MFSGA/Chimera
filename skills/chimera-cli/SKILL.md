---
name: chimera-cli
description: Inspect and control a running Chimera app from the terminal with chimera-cli. Use it to check the core status, list or switch proxies, change the proxy mode, manage profiles and subscriptions, toggle the system proxy or TUN, read connections, logs and traffic, or call any allowed RPC method.
---

# Controlling Chimera with `chimera-cli`

`chimera-cli` talks to one running Chimera app (or `chimera-server`)
through its local socket or an HTTP URL. It never starts the app, never retries a
change, and never falls back to another target.

## Ground rules

- Always pass `--json`. Output is the RPC result unchanged, and streams print one
  JSON object per line. Never parse the default tables.
- Start every session with `chimera-cli --json status`, then
  `chimera-cli --json methods`. `methods` lists what this caller may do; do not
  attempt commands it does not list.
- Treat queries as safe. Before any mutation, say what it will change and ask the
  user to confirm. Some mutations drop connections or restart the core; confirm those
  explicitly.
- `profile show` can print subscription URLs and credentials. Do not paste its output
  into replies or logs.
- Never create tokens, add contexts with tokens, or change remote-access settings (the
  `remote` commands, such as `chimera-cli remote status`) unless the user asks for
  exactly that. Never put a token on a command line.
- Never run several mutations in parallel. Run one, read its result, then continue.

## Checking the local integration

For setup issues, `chimera-cli --json install --check` and
`chimera-cli --json skill status` inspect this machine without connecting to
the app. Only install or repair a skill for the agent the user selected.
Do not share the local paths in these reports.

## Choosing the target

Resolution is strict and picks exactly one target: `--context <name>`, else the
`CHIMERA_URL` variable, else the current context, else the default local socket.
`--transport socket` or `--transport http` only checks that the resolved target uses
that transport. A failure to connect is final; do not retry against another target.
See [troubleshooting](references/troubleshooting.md) for contexts and tokens.

## Everyday commands

Read state:

- `chimera-cli --json status`
- `chimera-cli --json proxy groups`
- `chimera-cli --json profile list`
- `chimera-cli --json mode get`
- `chimera-cli --json sysproxy status`
- `chimera-cli --json tun status`
- `chimera-cli --json conn list`
- `chimera-cli --json logs tail --limit 50`
- `chimera-cli --json traffic`
- `chimera-cli --json config get`

Change state, after confirming with the user:

- `chimera-cli --json proxy select <group> <proxy>`
- `chimera-cli --json mode set <rule|global|direct>`
- `chimera-cli --json profile use <id>`
- `chimera-cli --json profile update <id>`
- `chimera-cli --json sysproxy on` and `chimera-cli --json sysproxy off`
- `chimera-cli --json tun on` and `chimera-cli --json tun off`
- `chimera-cli --json conn close --all` drops every connection.
- `chimera-cli --json core restart` drops every connection while the core restarts.

Streams (`logs tail -f`, `traffic -f`, `conn list -f`) run until interrupted. Prefer
the one-shot forms, or stop the stream after the lines you need.

Any other allowed command: `chimera-cli --json call <method> '<json object>'`.
Read the method name from `chimera-cli --json methods` and ask the user before
calling anything that changes state. See the [command reference](references/commands.md).

## Exit codes

| Code | Meaning                                             | What to do                                       |
| ---- | --------------------------------------------------- | ------------------------------------------------ |
| 0    | Success                                             | Continue.                                        |
| 1    | Application error from the app                      | Read the message; do not blindly retry.          |
| 2    | Usage error                                         | Fix the arguments.                               |
| 3    | Not reachable: app stopped, socket or HTTP disabled | Tell the user; do not try another target.        |
| 4    | Not authenticated, or the scope is denied           | Tell the user which scope is missing.            |
| 5    | Unsupported on this target or app version           | Pick another approach or report it.              |
| 6    | Applied, but part of the effect degraded            | The change is committed; report the degradation. |

Exit code 6 means the change took effect; do not repeat it. Read the degradation
on standard error and tell the user.
