#!/usr/bin/env bash
# ==============================================================================
# Archon Release Packaging Helper (Unix / macOS / Linux)
# Compiles, strips, packages, and generates SHA256 checksums for release targets.
# ==============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

# Default values
TARGET=""
VERSION=""
BINARY_PATH=""
OUT_DIR="${REPO_ROOT}/dist"
SKIP_BUILD=false

print_usage() {
    cat << EOF
Usage: $(basename "$0") [OPTIONS]

Options:
  -t, --target <TARGET>       Rust target triple (e.g. x86_64-unknown-linux-gnu, aarch64-apple-darwin)
  -v, --version <VERSION>     Release version tag (e.g. v1.0.0 or 1.0.0). Defaults to Cargo.toml version.
  -b, --binary <PATH>         Explicit path to compiled archon binary.
  -o, --out-dir <DIR>         Directory to write release archives (default: dist/).
      --skip-build            Skip cargo build if binary is missing.
  -h, --help                  Show this help message.

Supported Tier-1 Targets:
  - x86_64-unknown-linux-gnu
  - x86_64-unknown-linux-musl
  - aarch64-unknown-linux-gnu
  - aarch64-unknown-linux-musl
  - x86_64-apple-darwin
  - aarch64-apple-darwin
  - x86_64-pc-windows-msvc
EOF
}

# Parse CLI arguments
while [[ $# -gt 0 ]]; do
    case "$1" in
        -t|--target)
            TARGET="$2"
            shift 2
            ;;
        -v|--version)
            VERSION="$2"
            shift 2
            ;;
        -b|--binary)
            BINARY_PATH="$2"
            shift 2
            ;;
        -o|--out-dir)
            OUT_DIR="$2"
            shift 2
            ;;
        --skip-build)
            SKIP_BUILD=true
            shift
            ;;
        -h|--help)
            print_usage
            exit 0
            ;;
        *)
            echo "Error: Unknown argument '$1'" >&2
            print_usage
            exit 1
            ;;
    esac
done

cd "${REPO_ROOT}"

# Detect Host Target if not specified
if [ -z "${TARGET}" ]; then
    if command -v rustc >/dev/null 2>&1; then
        TARGET="$(rustc -vV | sed -n 's/^host: //p')"
    else
        ARCH="$(uname -m)"
        KERNEL="$(uname -s | tr '[:upper:]' '[:lower:]')"
        if [ "$KERNEL" = "darwin" ]; then
            TARGET="${ARCH}-apple-darwin"
        else
            TARGET="${ARCH}-unknown-linux-gnu"
        fi
    fi
fi

# Detect Version if not specified
if [ -z "${VERSION}" ]; then
    if [ -f "Cargo.toml" ]; then
        VERSION="$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/' || echo "0.1.0")"
    else
        VERSION="0.1.0"
    fi
fi

# Ensure version has 'v' prefix for release naming
if [[ ! "${VERSION}" =~ ^v ]]; then
    VERSION_TAG="v${VERSION}"
else
    VERSION_TAG="${VERSION}"
fi

echo "=========================================================="
echo " Archon Release Packaging Helper"
echo " Target:     ${TARGET}"
echo " Version:    ${VERSION_TAG}"
echo " Output Dir: ${OUT_DIR}"
echo "=========================================================="

# Locate or build archon binary
BIN_FILENAME="archon"
if [[ "${TARGET}" == *"windows"* ]]; then
    BIN_FILENAME="archon.exe"
fi

if [ -z "${BINARY_PATH}" ]; then
    CANDIDATE_1="target/${TARGET}/release/${BIN_FILENAME}"
    CANDIDATE_2="target/release/${BIN_FILENAME}"

    if [ -f "${CANDIDATE_1}" ]; then
        BINARY_PATH="${CANDIDATE_1}"
    elif [ -f "${CANDIDATE_2}" ]; then
        BINARY_PATH="${CANDIDATE_2}"
    elif [ "${SKIP_BUILD}" = false ]; then
        echo "Binary not found. Building archon for target ${TARGET}..."
        if rustup target list | grep -q "${TARGET} (installed)"; then
            cargo build --release --locked --bin archon --target "${TARGET}"
            BINARY_PATH="target/${TARGET}/release/${BIN_FILENAME}"
        else
            cargo build --release --locked --bin archon
            BINARY_PATH="target/release/${BIN_FILENAME}"
        fi
    else
        echo "Error: Binary not found and --skip-build was specified." >&2
        exit 1
    fi
fi

if [ ! -f "${BINARY_PATH}" ]; then
    echo "Error: Binary file '${BINARY_PATH}' does not exist!" >&2
    exit 1
fi

# Verify LICENSE and README.md exist
if [ ! -f "LICENSE" ]; then
    echo "Error: LICENSE file missing in repository root!" >&2
    exit 1
fi

if [ ! -f "README.md" ]; then
    echo "Error: README.md file missing in repository root!" >&2
    exit 1
fi

# Create Staging Directory
mkdir -p "${OUT_DIR}"
STAGE_NAME="archon-${VERSION_TAG}-${TARGET}"
STAGE_DIR="${OUT_DIR}/${STAGE_NAME}"
rm -rf "${STAGE_DIR}"
mkdir -p "${STAGE_DIR}"

echo "Staging release payload into ${STAGE_DIR}..."
cp "${BINARY_PATH}" "${STAGE_DIR}/${BIN_FILENAME}"
cp "LICENSE" "${STAGE_DIR}/LICENSE"
cp "README.md" "${STAGE_DIR}/README.md"

# Strip binary if possible
if command -v strip >/dev/null 2>&1 && [[ "${TARGET}" != *"windows"* ]]; then
    echo "Stripping binary symbols..."
    strip "${STAGE_DIR}/${BIN_FILENAME}" 2>/dev/null || true
fi

# Package archive
cd "${OUT_DIR}"
if [[ "${TARGET}" == *"windows"* ]]; then
    ARCHIVE_NAME="${STAGE_NAME}.zip"
    echo "Creating ZIP archive: ${ARCHIVE_NAME}..."
    if command -v zip >/dev/null 2>&1; then
        zip -r -q "${ARCHIVE_NAME}" "${STAGE_NAME}"
    else
        tar -czf "${STAGE_NAME}.tar.gz" "${STAGE_NAME}"
        ARCHIVE_NAME="${STAGE_NAME}.tar.gz"
    fi
else
    ARCHIVE_NAME="${STAGE_NAME}.tar.gz"
    echo "Creating tar.gz archive: ${ARCHIVE_NAME}..."
    tar -czf "${ARCHIVE_NAME}" "${STAGE_NAME}"
fi

# Clean up staging directory
rm -rf "${STAGE_NAME}"

# Generate SHA256 Checksum
echo "Computing SHA256 checksum..."
if command -v sha256sum >/dev/null 2>&1; then
    SHA_HASH="$(sha256sum "${ARCHIVE_NAME}" | awk '{print $1}')"
elif command -v shasum >/dev/null 2>&1; then
    SHA_HASH="$(shasum -a 256 "${ARCHIVE_NAME}" | awk '{print $1}')"
else
    echo "Error: Neither sha256sum nor shasum found to generate checksum!" >&2
    exit 1
fi

echo "${SHA_HASH}  ${ARCHIVE_NAME}" > "${ARCHIVE_NAME}.sha256"

# Update unified SHA256SUMS.txt in out-dir
# Remove any existing line for this archive and re-append
if [ -f "SHA256SUMS.txt" ]; then
    grep -v "${ARCHIVE_NAME}" SHA256SUMS.txt > SHA256SUMS.txt.tmp 2>/dev/null || true
    mv SHA256SUMS.txt.tmp SHA256SUMS.txt
fi
echo "${SHA_HASH}  ${ARCHIVE_NAME}" >> SHA256SUMS.txt
sort -k 2 -u SHA256SUMS.txt -o SHA256SUMS.txt

ARCHIVE_SIZE="$(du -h "${ARCHIVE_NAME}" | cut -f1)"

echo "=========================================================="
echo " Release Package Created Successfully!"
echo " Archive:  ${OUT_DIR}/${ARCHIVE_NAME} (${ARCHIVE_SIZE})"
echo " SHA256:   ${SHA_HASH}"
echo " Checksum: ${OUT_DIR}/${ARCHIVE_NAME}.sha256"
echo " Unified:  ${OUT_DIR}/SHA256SUMS.txt"
echo "=========================================================="
