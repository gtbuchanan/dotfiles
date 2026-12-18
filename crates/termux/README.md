# dotfiles-termux

What every Termux wrapper does around the command it wraps, as a library. It finds Termux's prefix, ends the wrapper when the prefix or the wrapped program is missing or a step fails, and hands the process over to the wrapped command. It also covers what a static Linux build needs here, where Android has no `/etc/resolv.conf` or standard CA paths, and the ssh-agent Termux starts only inside its own wrappers. Most items exist on unix only.

## Process and exit conventions

- `prefix` reads `TERMUX__PREFIX`, then `PREFIX`, skipping empty values, then falls back to `DEFAULT_PREFIX`. `var` reads an empty variable as unset, as `${name:-...}` does.
- `exec` replaces the process as a shell's `exec` does. It exits 127 when the command is not found and 126 otherwise. `installed_home` and `installed_shim` exit 127 likewise, and `installed_shim` points the user at `mise install`.
- `run_or_exit` runs a command and exits with its code on failure, or 127 when it cannot start. `exit_code` reports 128 plus the signal for a killed child.

## Running static Linux builds under Termux

- `with_ssl_cert_file` sets `SSL_CERT_FILE` to `$PREFIX/etc/tls/cert.pem` unless the caller set one.
- `proxied` runs a mise tool through `~/.local/lib/termux-proxy-exec`, which points it at the local privoxy and Termux's CA bundle. Static Go builds read `/etc/resolv.conf`, which Android lacks, and fall back to `localhost:53`; privoxy resolves names through bionic instead.
- `mise_shim` finds an executable mise shim under `~/.local/share/mise/shims`, for a wrapper that outranks the shim on PATH.
- `ssh_agent_socket` sources `libexec/source-ssh-agent.sh` and returns the `SSH_AUTH_SOCK` it sets, so Termux's own agent seeding stays in charge.
- The `dialog` module reads Termux:API dialogs, which reach the user when stdin is a pipe, as it is when git drives ssh.
