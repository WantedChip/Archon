$ErrorActionPreference = "Stop"

Write-Host "==========================================" -ForegroundColor Cyan
Write-Host " Archon E2E Polyglot Monorepo Test Matrix" -ForegroundColor Cyan
Write-Host " Platform: Windows ($([System.Environment]::OSVersion.VersionString))" -ForegroundColor Cyan
Write-Host "==========================================" -ForegroundColor Cyan

# Build target binary if not already built
Write-Host "Building Archon CLI..." -ForegroundColor Yellow
cargo build -p archon-cli
if ($LASTEXITCODE -ne 0) {
    Write-Error "Cargo build failed with exit code $LASTEXITCODE"
    exit $LASTEXITCODE
}

# Run End-to-End Integration Test Suite
Write-Host "Running E2E integration tests (archon-e2e-tests)..." -ForegroundColor Yellow
cargo test -p archon-e2e-tests --test e2e_polyglot_test --test e2e_baseline_test -- --nocapture
if ($LASTEXITCODE -ne 0) {
    Write-Error "E2E tests failed with exit code $LASTEXITCODE"
    exit $LASTEXITCODE
}

Write-Host "==========================================" -ForegroundColor Green
Write-Host " All E2E Matrix Tests Passed Successfully!" -ForegroundColor Green
Write-Host "==========================================" -ForegroundColor Green
