#!/usr/bin/env bash
# ==============================================================================
# Archon Universal Installer (macOS & Linux)
# Installs the pre-compiled Archon CLI binary with SHA256 checksum verification.
#
# Usage:
#   curl -fsSL https://archon.dev/install.sh | sh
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
    TAG="$(curl -fsSL "${LATEST_URL}" | grep '"tag_name":' | sed -E 's/.*"([^"]+)".*/\1/' || echo "v0.1.0")"
    if [ -z "${TAG}" ] || [ "${TAG}" = "null" ]; then
        TAG="v0.1.0"
    fi
else
    if [[ ! "${VERSION}" =~ ^v ]]; then
        TAG="v${VERSION}"
    else
        TAG="${VERSION}"
    fi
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

echo "Verifying SHA256 checksum..."
if curl -fsSL -o "SHA256SUMS.txt" "${CHECKSUMS_URL}" 2>/dev/null; then
    EXPECTED_HASH="$(grep "${ARCHIVE_NAME}" SHA256SUMS.txt | awk '{print $1}' || true)"
    if [ -n "${EXPECTED_HASH}" ]; then
        if command -v sha256sum >/dev/null 2>&1; then
            ACTUAL_HASH="$(sha256sum "${ARCHIVE_NAME}" | awk '{print $1}')"
        else
            ACTUAL_HASH="$(shasum -a 256 "${ARCHIVE_NAME}" | awk '{print $1}')"
        fi

        if [ "${EXPECTED_HASH}" != "${ACTUAL_HASH}" ]; then
            echo "Error: Checksum verification failed!" >&2
            echo "  Expected: ${EXPECTED_HASH}" >&2
            echo "  Actual:   ${ACTUAL_HASH}" >&2
            exit 1
        fi
        echo "✓ SHA256 checksum verified: ${ACTUAL_HASH}"
    fi
fi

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
