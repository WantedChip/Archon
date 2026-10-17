#!/usr/bin/env bash
set -euo pipefail

echo "========================================="
echo " Archon Performance Benchmark Suite (CI)"
echo "========================================="

# Run all micro and macro benchmarks with Criterion
echo "Executing Criterion benchmarks..."
cargo bench -p archon-benches -- --verbose

# Verify criterion HTML report generation
if [ -f "target/criterion/report/index.html" ]; then
    echo "Criterion HTML report successfully generated at target/criterion/report/index.html"
else
    echo "Warning: target/criterion/report/index.html not found"
fi

echo "All benchmarks completed successfully."
