# dsc-claude-mcp-server

The `Dotfiles/ClaudeMcpServer` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps one of Claude Code's user-scope MCP servers registered as declared, or unregistered. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-claude-mcp-server manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `handlesExist` and `implementsPretest`: it runs `claude` only when the server isn't held as declared.

## Instance properties

1. `name` (required) is the name Claude registers the server under.
1. `server` is the definition `claude mcp add-json` takes, such as `{"type": "http", "url": …}` or `{"type": "stdio", "command": …}`. It's required unless `_exist` is false.
1. `_exist` defaults to true. `false` keeps the server unregistered, and ignores `server`.

`get` and `test` report `server` as Claude holds it, and `_exist` false while it holds none under `name`. `test` adds `_inDesiredState`.

## Registration rules

1. `get` and `test` read `mcpServers` from `.claude.json` in `CLAUDE_CONFIG_DIR`, or in the home directory where that's unset, rather than run `claude mcp get`, which connects to the server to check its health.
1. A registered server is current when it holds every key of `server` at the same value. Claude fills in keys an instance can leave out, such as an empty `args` for a stdio server, so those don't count against it.
1. `set` replaces a server held otherwise through `claude mcp remove`, then `claude mcp add-json`, since `add-json` refuses a name already registered.
1. A server no instance names stays as a person left it.

## Platform behavior

It finds `claude` on PATH as `which` resolves it, so a `claude.exe` serves on Windows. On Android, `claude mcp` signals its whole process group as it exits, so the resource starts it in a group of its own.
