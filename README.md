# bosh

[![CI](https://github.com/seberatolmez/bosh/actions/workflows/ci.yml/badge.svg)](https://github.com/seberatolmez/bosh/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/seberatolmez/bosh)](https://github.com/seberatolmez/bosh/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
![Platform: Linux x86_64 / arm64](https://img.shields.io/badge/platform-Linux%20x86__64%20%7C%20arm64-lightgrey)
![Static musl](https://img.shields.io/badge/~680KB-static%20musl-green)

**A zero-dependency, typo-tolerant shell wrapper for `/bin/bash` with live inline ghost suggestions and mid-path beam search — built for remote Linux VMs.**

![bosh demo](assets/demo.gif)

## Why `bosh`?

Standard Bash `<Tab>` stops working the moment one character in an earlier directory segment is mistyped (`cd srv/paymnts/confgs` gives nothing). Switching remote VMs to Zsh/Fish means maintaining dotfiles everywhere, and post-error tools like `thefuck` only help *after* a command fails.

`bosh` ships as a **single ~680 KB static Rust binary** that wraps your existing `/bin/bash` over a lightweight PTY. No dotfiles, no root access, no SSH client lock-in — and whenever `bosh` has nothing to add, it gets out of your way cleanly.

## How `bosh` Compares to Alternatives

| Tool | Wraps existing Bash | Zero remote deps | Live mid-path typo fix | Inline ghost preview | Single static binary |
| :--- | :---: | :---: | :---: | :---: | :---: |
| Plain Bash / Readline | — | Yes | No | No | Built-in |
| Zsh (`zsh-autosuggestions`) / Fish | Replaces shell | Needs shell + plugins | Fish prefix only | Yes | No |
| `ble.sh` | Yes (pure Bash) | Single script load | No | Yes | No |
| `thefuck` / `pay-respects` | Post-error alias | Needs runtime / install | After command fails | No | Only `pay-respects` |
| `zoxide` / `fzf` | Complementary | Single binary | Directory jump / fuzzy UI | Preview pane | Yes |
| **`bosh`** | **Yes (`/bin/bash` PTY)** | **Yes** | **Yes (`K = 3` beam search)** | **Yes** | **Yes (~680 KB)** |

> `zoxide` and `fzf` pair great with `bosh`: keep `Ctrl+R` (`fzf`/`hstr`) and `z` for fuzzy jumps, and let `bosh` catch live typos across `cd`, `cat`, `rm`, `mkdir`, `nano`, and `sudo` arguments as you type.

## Features & Focused Demos

- **Mid-path beam search (`K = 3`):** Resolves typos across nested path segments (`cd srv/paymnts/confgs` → `↳ srv/payments/configs/`) and cycles ambiguity with a compact `Tab` bar.
- **Weighted command & QWERTY scoring:** Corrects frequent admin typos (`gerp` → `grep`, `gti` → `git`, `systmectl` → `systemctl`) ranked by adjacent transposition and history frequency.
- **Context-aware parser:** Unwraps `sudo`/`env`/`nohup`, tracks virtual `cwd` across `cd a && cat b`, filters non-executable dotfiles for `./` commands, protects `mkdir`/`touch` targets, and safely single-quotes spaces while keeping `~/` expandable.
- **Non-blocking async directory cache:** Runs bounded `readdir` (`5,000` entry cap, 2s TTL) on background workers (`30 ms` live / `150 ms` Tab budget) so hung NFS/sshfs mounts never freeze keystrokes.

<details>
<summary>Demo 1 — Context-Aware Parsing: Chained <code>cd &amp;&amp;</code>, <code>sudo</code>, <code>mkdir</code>, and Space Quoting</summary>

<br>

![bosh context-aware completion demo](assets/demo-context.gif)

</details>

<details>
<summary>Demo 2 — Safety Guards &amp; Seamless Bash Handoff: <code>⚠</code> Warning, Digit Guard, No Auto-Fix on Enter, and <code>Tab</code> Yield</summary>

<br>

![bosh safety and handoff demo](assets/demo-safety.gif)

</details>

## Keybindings

| Key | Behavior |
| :--- | :--- |
| `Tab` | Accepts inline typo fix (`↳` / `⚠`) or path/command completion; yields to Bash if no suggestion exists |
| `Tab` × 2 | Opens the compact candidate bar (up to 5 matches) and cycles selections |
| `→` (at EOL) | Accepts a full-line history ghost suggestion or token prefix completion |
| `Enter` | Always strips ghost preview and submits **only what you typed** (never auto-applies unaccepted typos) |
| `↑` / `↓` | Navigates command history while preserving your current typed draft |
| `Ctrl+C` | Clears ghost preview cleanly and passes interrupt to Bash |
| `Ctrl+R`, `Esc`, unknown keys | Hands the current line + cursor position back to Bash and stays in transparent passthrough until the next prompt |

## Safety Guarantees

| Guard | Behavior |
| :--- | :--- |
| **No auto-fix on `Enter`** | Unaccepted typo fixes are **never** rewritten when submitting a command. |
| **Strict digit protection** | Never fixes across numbers (`v3` will never suggest `v1` or `v2`; `log.1` stays `log.1`). |
| **Destructive `⚠` warning** | Highlights typo suggestions for `rm`, `rmdir`, `mv`, `dd`, `kill`, `chmod`, `chown`, etc. in red (`⚠`). |
| **New-target protection** | Commands like `mkdir` and `touch` only correct parent directories, leaving the new target name untouched. |
| **Remote & expansion guard** | Skips remote targets (`ssh`, `scp`, `rsync`, `docker exec`), `$VAR`, globs (`*.log`), braces, and URLs. |
| **Incomplete directory guard** | Suppresses typo suggestions on `EACCES`, directories over `5,000` entries, or timed-out network mounts. |
| **Secret, spoofing & panic safety** | Honors `HISTCONTROL=ignorespace`, authenticates `OSC 7337` hooks with a per-session 64-bit nonce, isolates `tmux` panes via `BOSH_PTY`, and falls back permanently to raw `PASSTHROUGH` on panic or Bash `< 4.4`. |

## Quick Install (Linux x86_64 & arm64)

Download the static release binary directly onto your Linux VM or machine (no root or Rust toolchain required):

```bash
OS=$(uname -s)
ARCH=$(uname -m)
if [ "$OS" != "Linux" ]; then
  echo "Prebuilt binaries currently target Linux only (macOS support is on the roadmap)."
  exit 1
fi

case "$ARCH" in
  x86_64)        ASSET="bosh-linux-x86_64" ;;
  aarch64|arm64) ASSET="bosh-linux-aarch64" ;;
  *) echo "Unsupported architecture: $ARCH"; exit 1 ;;
esac

mkdir -p ~/.local/bin
curl -fsSL "https://github.com/seberatolmez/bosh/releases/latest/download/${ASSET}" -o ~/.local/bin/bosh
chmod +x ~/.local/bin/bosh
```

Optional checksum verification against the release manifest:

```bash
curl -fsSL "https://github.com/seberatolmez/bosh/releases/latest/download/SHA256SUMS.txt" | grep "$ASSET"
sha256sum ~/.local/bin/bosh
```

Run `bosh` opt-in inside any interactive VM session (ensure `~/.local/bin` is on your `PATH`). To auto-launch only for interactive TTY logins without affecting `scp`, `rsync`, `ansible`, or nested `tmux` panes, append this guarded snippet to `~/.bashrc`:

```bash
if [ -t 0 ] && [ -t 1 ] && [ "${BOSH_PTY:-}" != "$(tty 2>/dev/null)" ] && command -v bosh >/dev/null 2>&1; then
    exec bosh
fi
```

Uninstall cleanly by removing the `~/.bashrc` snippet and deleting `~/.local/bin/bosh`.

## How It Works & Current Scope

`bosh` loads an ephemeral `memfd` rcfile via `--rcfile /proc/self/fd/<fd>` into `/bin/bash`, chaining your `PROMPT_COMMAND`, `PS0`, `PS1`, and `PS2` with nonce-authenticated `OSC 7337` boundary markers. When Bash is idle at a primary prompt, a minimal line editor computes suggestions and prints inline ANSI ghost previews; as soon as a command executes, an alternate screen (`vim`, `less`, `hstr`) opens, silent password input starts (`read -s`), or Bash-native completion (`git checkout <Tab>`) is needed, `bosh` switches transparently to byte-for-byte passthrough.

**Current scope & non-goals (`v0.1`):**
- **Linux only** (`pty`, `termios`, `memfd_create`, `/proc/<pid>/cwd`); non-TTY invocations, `-c` commands, and Bash `< 4.4` transparently fall back to `/bin/bash`.
- Indexes `$PATH` binaries and Bash builtins; dynamic inspection of user-defined shell aliases/functions is not yet wired in `v0.1`.
- Not a replacement for `/bin/bash` — your existing `.bashrc`, keybindings, and job control remain authoritative.

## Build & Test from Source

With Rust installed locally on Linux:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release --target x86_64-unknown-linux-musl
```

Using [Dockerfile.dev](Dockerfile.dev) on Windows/macOS to run the full Linux PTY & `tmux` integration suite:

```bash
docker build -f Dockerfile.dev -t bosh-dev .
docker run --rm -v "${PWD}:/work" -w /work bosh-dev bash -c "cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test"
```

Automated end-to-end PTY UX smoke suite (also executed on CI):

```bash
python3 scripts/smoke_pty.py --bin target/x86_64-unknown-linux-musl/release/bosh
```

For architectural invariants and layout, see [AGENTS.md](AGENTS.md).

## Contributing

Issues and pull requests are welcome! Before opening a PR, please verify formatting, strict Clippy lints (`unwrap_used`/`panic`/`indexing_slicing`/`string_slice` denied), and the Linux PTY integration tests via `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`.

## License

[MIT](LICENSE)
