# docker-buildx

Termux's buildx CLI plugin. Termux's `docker-cli` ships without buildx, so a chezmoi external fetches Docker's static build. This launcher, installed in `~/.docker/cli-plugins`, runs `~/.local/share/buildx/buildx` with the plugin's arguments and sets `SSL_CERT_FILE` to Termux's CA bundle (`$PREFIX/etc/tls/cert.pem`) unless the caller already set one.

## Why the launcher sets SSL_CERT_FILE

Docker builds buildx with stock Go, which reads CA roots from the standard Linux paths under `/etc` and finds none on Android. Every registry call buildx makes itself then fails to verify: `imagetools`, and the token fetches a BuildKit build sends back to the client. Termux's `docker-cli` is built with Termux's Go, which reads Termux's bundle already, so the fault is buildx's alone. The fix lives here rather than in the `docker` wrapper because Compose bypasses that wrapper. See [docs/avf.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/avf.md) for how the VM and the plugin fit together.

## Platform and failure modes of the buildx launcher

Termux only; elsewhere the binary reports that and exits 1. It exits 127 when the home directory is unknown or the fetched binary is missing, and 126 when that binary cannot be executed. `tests/launcher.rs` covers the launch against stubs.
