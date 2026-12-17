#!/bin/sh
set -eu

# Offline smoke tests for install.sh and `bosh uninstall`.
# Usage: sh scripts/test_install_sh.sh <path-to-bosh-binary>

if [ "$#" -lt 1 ]; then
    printf 'Usage: %s <path-to-bosh-binary>\n' "$0" >&2
    exit 1
fi

BOSH_BIN="$1"
[ -x "$BOSH_BIN" ] || {
    printf 'error: binary is not executable: %s\n' "$BOSH_BIN" >&2
    exit 1
}

SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH='' cd -- "${SCRIPT_DIR}/.." && pwd)
INSTALLER="${REPO_ROOT}/install.sh"

# Ensure Unix LF line endings and POSIX syntax.
if [ "$(wc -c < "$INSTALLER")" -ne "$(tr -d '\r' < "$INSTALLER" | wc -c)" ]; then
    printf 'FAIL: install.sh contains CRLF characters\n' >&2
    exit 1
fi
sh -n "$INSTALLER"
printf '[PASS] install.sh syntax and LF check\n'

uname_s=$(uname -s)
uname_m=$(uname -m)
case "${uname_s}:${uname_m}" in
    Linux:x86_64|Linux:amd64) ASSET="bosh-linux-x86_64" ;;
    Linux:aarch64|Linux:arm64) ASSET="bosh-linux-aarch64" ;;
    Darwin:arm64|Darwin:aarch64) ASSET="bosh-darwin-arm64" ;;
    Darwin:x86_64|Darwin:amd64) ASSET="bosh-darwin-x86_64" ;;
    *)
        printf 'error: unsupported test host: %s/%s\n' "$uname_s" "$uname_m" >&2
        exit 1
        ;;
esac

compute_sha256() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | awk '{print $1}'
    else
        openssl dgst -sha256 "$1" | awk '{print $NF}'
    fi
}

TMP_WORK=$(mktemp -d "${TMPDIR:-/tmp}/bosh_inst_test.XXXXXX")
cleanup() {
    rm -rf "$TMP_WORK"
}
trap cleanup EXIT HUP INT TERM

MIRROR="${TMP_WORK}/mirror"
FAKE_HOME="${TMP_WORK}/home"
INSTALL_DIR="${FAKE_HOME}/.local/bin"
mkdir -p "$MIRROR" "$FAKE_HOME"

cp "$BOSH_BIN" "${MIRROR}/${ASSET}"
DIGEST=$(compute_sha256 "${MIRROR}/${ASSET}")
printf '%s  %s\n' "$DIGEST" "$ASSET" > "${MIRROR}/SHA256SUMS.txt"

if [ "$uname_s" = "Darwin" ]; then
    TARGET_RC="${FAKE_HOME}/.bash_profile"
else
    TARGET_RC="${FAKE_HOME}/.bashrc"
fi
printf 'export EXISTING_USER_VAR=keep_me\n' > "$TARGET_RC"

# 1. Install with --init and verify version + hook creation.
HOME="$FAKE_HOME" BOSH_DOWNLOAD_BASE_URL="file://${MIRROR}" \
    sh "$INSTALLER" --install-dir "$INSTALL_DIR" --init
[ -x "${INSTALL_DIR}/bosh" ]
"${INSTALL_DIR}/bosh" --version | grep -q '^bosh '
grep -Fq '# >>> bosh initialize >>>' "$TARGET_RC"
grep -Fq 'export EXISTING_USER_VAR=keep_me' "$TARGET_RC"
printf '[PASS] install.sh --init installed binary and appended hook\n'

# 2. Re-running --init is idempotent (exactly 1 marker).
HOME="$FAKE_HOME" BOSH_DOWNLOAD_BASE_URL="file://${MIRROR}" \
    sh "$INSTALLER" --install-dir "$INSTALL_DIR" --init
MARKER_COUNT=$(grep -c '# >>> bosh initialize >>>' "$TARGET_RC")
[ "$MARKER_COUNT" -eq 1 ]
printf '[PASS] install.sh --init is idempotent\n'

# 3. Tampered checksum aborts and preserves existing binary.
cp "${MIRROR}/SHA256SUMS.txt" "${MIRROR}/SHA256SUMS.txt.bak"
printf '%s  %s\n' "0000000000000000000000000000000000000000000000000000000000000000" "$ASSET" > "${MIRROR}/SHA256SUMS.txt"
if HOME="$FAKE_HOME" BOSH_DOWNLOAD_BASE_URL="file://${MIRROR}" \
    sh "$INSTALLER" --install-dir "$INSTALL_DIR" >/dev/null 2>&1; then
    printf 'FAIL: tampered checksum unexpectedly succeeded\n' >&2
    exit 1
fi
[ -x "${INSTALL_DIR}/bosh" ]
mv -f "${MIRROR}/SHA256SUMS.txt.bak" "${MIRROR}/SHA256SUMS.txt"
printf '[PASS] install.sh rejects mismatched SHA-256 checksum\n'

# 4. `bosh uninstall --dry-run` leaves binary & hook intact.
HOME="$FAKE_HOME" "${INSTALL_DIR}/bosh" uninstall --dry-run
[ -x "${INSTALL_DIR}/bosh" ]
grep -Fq '# >>> bosh initialize >>>' "$TARGET_RC"
printf '[PASS] bosh uninstall --dry-run leaves files untouched\n'

# 5. `bosh uninstall` removes binary & hook while keeping unrelated RC content.
HOME="$FAKE_HOME" "${INSTALL_DIR}/bosh" uninstall
[ ! -e "${INSTALL_DIR}/bosh" ]
if grep -Fq '# >>> bosh initialize >>>' "$TARGET_RC"; then
    printf 'FAIL: bosh hook still present after bosh uninstall\n' >&2
    exit 1
fi
grep -Fq 'export EXISTING_USER_VAR=keep_me' "$TARGET_RC"
printf '[PASS] bosh uninstall cleanly removed binary and hook\n'

# 6. Re-install then `install.sh --uninstall` also cleans up everything.
HOME="$FAKE_HOME" BOSH_DOWNLOAD_BASE_URL="file://${MIRROR}" \
    sh "$INSTALLER" --install-dir "$INSTALL_DIR" --init
[ -x "${INSTALL_DIR}/bosh" ]
grep -Fq '# >>> bosh initialize >>>' "$TARGET_RC"

HOME="$FAKE_HOME" sh "$INSTALLER" --install-dir "$INSTALL_DIR" --uninstall
[ ! -e "${INSTALL_DIR}/bosh" ]
if grep -Fq '# >>> bosh initialize >>>' "$TARGET_RC"; then
    printf 'FAIL: bosh hook still present after install.sh --uninstall\n' >&2
    exit 1
fi
grep -Fq 'export EXISTING_USER_VAR=keep_me' "$TARGET_RC"
printf '[PASS] install.sh --uninstall cleanly removed binary and hook\n'
