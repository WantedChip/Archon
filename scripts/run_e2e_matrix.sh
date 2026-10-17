#!/usr/bin/env bash
set -euo pipefail

echo "=========================================="
echo " Archon E2E Polyglot Monorepo Test Matrix"
echo " Platform: $(uname -s 2>/dev/null || echo 'Unknown') $(uname -m 2>/dev/null || echo '')"
echo "=========================================="

# Build target binary if not already built
echo "Building Archon CLI..."
cargo build -p archon-cli

# Run End-to-End Integration Test Suite
echo "Running E2E integration tests (archon-e2e-tests)..."
cargo test -p archon-e2e-tests --test e2e_polyglot_test --test e2e_baseline_test -- --nocapture

echo "=========================================="
echo " All E2E Matrix Tests Passed Successfully!"
echo "=========================================="
