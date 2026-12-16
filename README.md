# bosh

[![CI](https://github.com/seberatolmez/bosh/actions/workflows/ci.yml/badge.svg)](https://github.com/seberatolmez/bosh/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

**bosh** is a lightweight, single-binary Linux shell wrapper around `/bin/bash` that provides **live inline ghost suggestions** and **typo-tolerant path and command completion** (including mid-path segments) directly inside remote VM sessions.

![bosh demo](assets/demo.gif)

## Why bosh?

- **Mid-path beam search (`K = 3`):** Corrects typos across multiple nested directory segments simultaneously (e.g., `cd dsaoce9/reps` → `↳ dspace9/repos/`) and cycles ambiguity with a compact multi-Tab bar.
- **Live inline ghost suggestions:** History prefixes (`→`), token completions (`Tab` / `→`), typo fixes (`↳`), and destructive warnings (`⚠`) render without blocking your terminal.
- **Client-agnostic & zero remote dependencies:** Ships as a single static `musl` Linux binary (`~680 KB`, installable without root). Works identically over direct SSH, bastion/jump hosts, Windows Terminal, iTerm2, MobaXterm, and VS Code Remote.
- **Never fights Bash:** Preserves your `PS1`, `PROMPT_COMMAND`, aliases, and history. Pressing `Ctrl+R`, `Tab` with no completion (e.g., `git checkout `), or unknown shortcuts yields the buffer and cursor offset straight back to Bash.

## Safety Guarantees

| Guard | Behavior |
| :--- | :--- |
| **No auto-fix on `Enter`** | Unaccepted typo fixes are **never** rewritten on submit; you stay in full control. |
| **Strict digit protection** | Never corrects across numbers (`dspace7` will never suggest `dspace9`; `log.1` stays `log.1`). |
| **Destructive `⚠` warning** | Highlights typos for `rm`, `mv`, `dd`, `kill`, `chmod`, `chown`, etc. in red (`⚠`). |
| **New-target protection** | Commands like `mkdir` and `touch` only fix parent directories, never your new target name. |
| **Remote & expansion guard** | Skips remote paths (`ssh`, `scp`, `rsync`, `docker exec`), `$VAR`, globs (`*.log`), braces, and URLs. |
| **Non-blocking & incomplete guard** | Background `readdir` with strict timeouts (`30ms` live / `150ms` Tab); suppresses typo fixes on `EACCES`, truncated (`> 5,000` entries), or timed-out mounts. |
| **Secret-safe & panic-safe** | Respects `HISTCONTROL=ignorespace`, neutralizes forged `OSC` markers via per-session nonce, and degrades permanently to raw `PASSTHROUGH` on panic or Bash `< 4.4`. |

## Quick Install (Linux x86_64 & arm64)

Download the static release binary directly to your VM (no root or Rust toolchain required):

```bash
ARCH=$(uname -m)
case "$ARCH" in
  x86_64)  ASSET="bosh-linux-x86_64" ;;
  aarch64|arm64) ASSET="bosh-linux-aarch64" ;;
  *) echo "Unsupported architecture: $ARCH"; exit 1 ;;
esac

mkdir -p ~/.local/bin
curl -fsSL "https://github.com/seberatolmez/bosh/releases/latest/download/${ASSET}" -o ~/.local/bin/bosh
chmod +x ~/.local/bin/bosh
```

Run `bosh` opt-in whenever you enter an interactive VM session (ensure `~/.local/bin` is on your `PATH`).

To launch automatically only for interactive SSH logins without affecting `scp`, `rsync`, `ansible`, or `tmux` panes, append this guarded snippet to `~/.bashrc`:

```bash
if [ -t 0 ] && [ -t 1 ] && [ "${BOSH_PTY:-}" != "$(tty 2>/dev/null)" ] && command -v bosh >/dev/null 2>&1; then
    exec bosh
fi
```

On non-TTY invocations (`scp`, `rsync`, `ansible`, `ssh vm 'cmd'`), `-c` commands, or Bash versions older than `4.4`, `bosh` transparently delegates directly to `/bin/bash`.

## Build & Test from Source

With Rust installed locally on Linux:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release --target x86_64-unknown-linux-musl
```

Using [Dockerfile.dev](Dockerfile.dev) on Windows/macOS to run the full Linux PTY & `tmux` suite:

```bash
docker build -f Dockerfile.dev -t bosh-dev .
docker run --rm -v "${PWD}:/work" -w /work bosh-dev bash -c "cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test"
```

Automated end-to-end PTY smoke suite (also executed by CI):

```bash
python3 scripts/smoke_pty.py --bin target/x86_64-unknown-linux-musl/release/bosh
```

For architectural invariants, see [AGENTS.md](AGENTS.md).

## License

[MIT](LICENSE)
