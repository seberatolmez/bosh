# bosh

**bosh** is a lightweight, single-binary Linux shell wrapper around `/bin/bash` that provides **live inline ghost suggestions** and **typo-tolerant path and command completion** (including mid-path segments) on remote VMs.

- **Client-agnostic:** Works identically over direct SSH, bastion/jump hosts, Windows Terminal, iTerm2, MobaXterm, or VS Code Remote.
- **Zero remote dependencies:** Ships as a single static `musl` Linux binary (installable without root under `~/.local/bin/bosh`).
- **Never fights Bash:** Preserves your `PS1`, `PROMPT_COMMAND`, aliases, and history. When `bosh` has no suggestion or you press a Bash-native key (`Ctrl+R`, `Tab` on `git checkout`, `Esc` / vi mode), it hands the buffer and cursor position cleanly back to Bash.

## Architecture & Contributor Guide

- [AGENTS.md](AGENTS.md)

## Development, Linting, and Tests

If Rust is installed locally:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Using [Dockerfile.dev](Dockerfile.dev) on Windows/macOS to build and run the full Linux PTY test suite:

```bash
docker build -f Dockerfile.dev -t bosh-dev .
docker run --rm -v "${PWD}:/workspace" bosh-dev bash -c "cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test"
```

Static Linux (`musl`) release build:

```bash
docker run --rm -v "${PWD}:/workspace" bosh-dev bash -c "cargo build --release --target x86_64-unknown-linux-musl"
```

## Installing on a Linux VM

1. Build the static `x86_64-unknown-linux-musl` binary and copy it to your VM (no root required):

```bash
scp target/x86_64-unknown-linux-musl/release/bosh user@vm:~/.local/bin/bosh
ssh user@vm "chmod +x ~/.local/bin/bosh"
```

2. Run `bosh` opt-in whenever you enter an interactive VM session (ensure `~/.local/bin` is on your `PATH`).

   If you want it to launch automatically only for interactive SSH logins without affecting `scp`, `rsync`, `ansible`, or `tmux` panes, you can add this guarded snippet to the end of `~/.bashrc`:

```bash
if [ -t 0 ] && [ -t 1 ] && [ "${BOSH_PTY:-}" != "$(tty 2>/dev/null)" ] && command -v bosh >/dev/null 2>&1; then
    exec bosh
fi
```

On non-TTY invocations (`scp`, `rsync`, `ansible`, `ssh vm 'cmd'`), `-c` commands, or Bash versions older than `4.4`, `bosh` transparently delegates directly to `/bin/bash`.
