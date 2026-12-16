# bosh

**bosh** (*Berat Ölmez Shell*), Linux VM'ler üzerinde mevcut `/bin/bash` oturumunu bozmadan saran, tek static binary olarak çalışan, **yazarken canlı soluk öneri** ve **orta dizin dahil typo-tolerant tamamlama** sunan hafif bir shell katmanıdır.

- İstemci bağımsızdır: Doğrudan SSH, bastion/jump host, Windows Terminal, iTerm2, MobaXterm veya VS Code Remote fark etmeksizin çalışır.
- Uzak VM'e sıfır bağımlılıkla (root gerekmeden `~/.local/bin/bosh`) kurulur.
- Oturum kontrolünü asla zorla elinde tutmaz; öneri yoksa veya Bash'e özel bir tuşa basılırsa satırı imleç konumuyla birlikte yerel Bash'e devreder.

## Mimari & Geliştirici Kılavuzu

- [AGENTS.md](AGENTS.md)

## Geliştirme, Linter ve Test

Yerel ortamda Rust kuruluysa:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Windows üzerinde Linux PTY katmanını da derleyip test etmek için [Dockerfile.dev](Dockerfile.dev) kullanılabilir:

```bash
docker build -f Dockerfile.dev -t bosh-dev .
docker run --rm -it -v "${PWD}:/workspace" bosh-dev bash -c "cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test"
```

Static Linux (`musl`) release derlemesi:

```bash
docker run --rm -v "${PWD}:/workspace" bosh-dev bash -c "cargo build --release --target x86_64-unknown-linux-musl"
```

## Kurulum Konsepti (Opt-in)

VM üzerinde kullanıcı isterse `bosh` komutunu doğrudan çalıştırarak korumalı oturum açar; non-TTY bağlantılarda (`scp`, `rsync`, `ansible`, `ssh vm 'cmd'`) ve desteklenmeyen eski Bash sürümlerinde otomatik olarak doğrudan `/bin/bash`'e düşer.
