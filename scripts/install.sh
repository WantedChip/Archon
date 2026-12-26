#!/usr/bin/env bash
# ==============================================================================
# Archon Universal Installer (macOS & Linux)
# Installs the pre-compiled Archon CLI binary with fail-closed SHA256 verification.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/WantedChip/archon/main/scripts/install.sh | bash
# ==============================================================================
set -euo pipefail

REPO="WantedChip/archon"
INSTALL_DIR="${HOME}/.local/bin"
VERSION="${ARCHON_VERSION:-latest}"

echo "=============================================="
echo " Archon CLI Binary Installer"
echo "=============================================="

# Detect OS
OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
case "${OS}" in
    linux*)  PLATFORM="unknown-linux" ;;
    darwin*) PLATFORM="apple-darwin" ;;
    *)
        echo "Error: Unsupported operating system: ${OS}" >&2
        exit 1
        ;;
esac

# Detect Architecture
ARCH="$(uname -m)"
case "${ARCH}" in
    x86_64|amd64) ARCH="x86_64" ;;
    aarch64|arm64) ARCH="aarch64" ;;
    *)
        echo "Error: Unsupported architecture: ${ARCH}" >&2
        exit 1
        ;;
esac

# Detect C Library (GNU vs MUSL on Linux)
ENV_SUFFIX=""
if [ "${PLATFORM}" = "unknown-linux" ]; then
    if ldd /bin/ls 2>&1 | grep -q 'musl' || [ -f /lib/ld-musl-x86_64.so.1 ] || [ -f /lib/ld-musl-aarch64.so.1 ]; then
        ENV_SUFFIX="-musl"
    else
        ENV_SUFFIX="-gnu"
    fi
fi

TARGET="${ARCH}-${PLATFORM}${ENV_SUFFIX}"
echo "Detected target: ${TARGET}"

# Resolve Release Tag
if [ "${VERSION}" = "latest" ]; then
    echo "Resolving latest release tag from GitHub..."
    LATEST_URL="https://api.github.com/repos/${REPO}/releases/latest"
    TAG="$(curl -fsSL "${LATEST_URL}" | grep '"tag_name":' | sed -E 's/.*"([^"]+)".*/\1/' | head -n1 || true)"
    if [ -z "${TAG}" ] || [ "${TAG}" = "null" ]; then
        echo "Error: Failed to resolve latest release tag from ${LATEST_URL}." >&2
        echo "Set ARCHON_VERSION (e.g. ARCHON_VERSION=v1.0.0) or build from source with 'cargo install archon-cli --locked'." >&2
        exit 1
    fi
else
    if [[ ! "${VERSION}" =~ ^v ]]; then
        TAG="v${VERSION}"
    else
        TAG="${VERSION}"
    fi
fi

if [[ ! "${TAG}" =~ ^v?[0-9]+\.[0-9]+\.[0-9]+(-[A-Za-z0-9.-]+)?$ ]]; then
    echo "Error: Invalid release tag format: '${TAG}'" >&2
    exit 1
fi

echo "Installing Archon version: ${TAG}"

ARCHIVE_NAME="archon-${TAG}-${TARGET}.tar.gz"
DOWNLOAD_URL="https://github.com/${REPO}/releases/download/${TAG}/${ARCHIVE_NAME}"
CHECKSUMS_URL="https://github.com/${REPO}/releases/download/${TAG}/SHA256SUMS.txt"

TMP_DIR="$(mktemp -d 2>/dev/null || mktemp -d -t 'archon-install')"
trap 'rm -rf "${TMP_DIR}"' EXIT

cd "${TMP_DIR}"

echo "Downloading ${ARCHIVE_NAME}..."
if ! curl -fsSL -o "${ARCHIVE_NAME}" "${DOWNLOAD_URL}"; then
    echo "Error: Failed to download release archive from ${DOWNLOAD_URL}" >&2
    exit 1
fi

echo "Downloading and verifying SHA256SUMS.txt (fail-closed)..."
if ! curl -fsSL -o "SHA256SUMS.txt" "${CHECKSUMS_URL}"; then
    echo "Error: Failed to download SHA256SUMS.txt from ${CHECKSUMS_URL}. Refusing to install unverified binary." >&2
    exit 1
fi

EXPECTED_HASH="$(awk -v f="${ARCHIVE_NAME}" '$2 == f || $2 == "./"f {print tolower($1); exit}' SHA256SUMS.txt)"
if [ -z "${EXPECTED_HASH}" ]; then
    echo "Error: No checksum entry found for '${ARCHIVE_NAME}' in SHA256SUMS.txt. Refusing to install unverified binary." >&2
    exit 1
fi

if [[ ! "${EXPECTED_HASH}" =~ ^[0-9a-f]{64}$ ]]; then
    echo "Error: Invalid SHA256 hash format for '${ARCHIVE_NAME}': '${EXPECTED_HASH}'" >&2
    exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
    ACTUAL_HASH="$(sha256sum "${ARCHIVE_NAME}" | awk '{print tolower($1)}')"
elif command -v shasum >/dev/null 2>&1; then
    ACTUAL_HASH="$(shasum -a 256 "${ARCHIVE_NAME}" | awk '{print tolower($1)}')"
else
    echo "Error: Neither sha256sum nor shasum is available to verify archive integrity." >&2
    exit 1
fi

if [ "${EXPECTED_HASH}" != "${ACTUAL_HASH}" ]; then
    echo "Error: Checksum verification failed!" >&2
    echo "  Expected: ${EXPECTED_HASH}" >&2
    echo "  Actual:   ${ACTUAL_HASH}" >&2
    exit 1
fi
echo "✓ SHA256 checksum verified: ${ACTUAL_HASH}"

# Extract archive
echo "Extracting binary..."
tar -xzf "${ARCHIVE_NAME}"

# Locate extracted binary
EXTRACTED_BIN="$(find . -type f -name archon | head -n1)"
if [ -z "${EXTRACTED_BIN}" ]; then
    echo "Error: Could not locate archon binary inside archive." >&2
    exit 1
fi

mkdir -p "${INSTALL_DIR}"
chmod +x "${EXTRACTED_BIN}"
mv "${EXTRACTED_BIN}" "${INSTALL_DIR}/archon"

echo "=============================================="
echo " Archon CLI installed to: ${INSTALL_DIR}/archon"
echo "=============================================="

# Check if INSTALL_DIR is in PATH
case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
        echo ""
        echo "Note: ${INSTALL_DIR} is not in your PATH."
        echo "Add it by adding the following to your shell profile (~/.bashrc, ~/.zshrc):"
        echo ""
        echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
        echo ""
        ;;
esac

echo "Run 'archon --version' to get started."
