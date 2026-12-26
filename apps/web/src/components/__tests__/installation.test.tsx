import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/react';
import { DocViewer } from '../docs/DocViewer';
import { installationMd } from '../../docs';

describe('Installation Documentation (v1.0.0)', () => {
  it('loads installation markdown with comprehensive technical content', () => {
    expect(installationMd).toBeDefined();
    expect(installationMd.length).toBeGreaterThan(500);
  });

  it('documents repository install scripts and marks unreleased channels honestly', () => {
    expect(installationMd).toContain('scripts/install.sh');
    expect(installationMd).toContain('scripts/install.ps1');
    expect(installationMd).toContain('planned / unreleased');
    expect(installationMd).toContain('cargo install --path crates/archon-cli --locked');
  });

  it('documents all 7 tier-1 target triples in the target matrix', () => {
    const targets = [
      'x86_64-unknown-linux-gnu',
      'x86_64-unknown-linux-musl',
      'aarch64-unknown-linux-gnu',
      'aarch64-unknown-linux-musl',
      'x86_64-apple-darwin',
      'aarch64-apple-darwin',
      'x86_64-pc-windows-msvc',
    ];

    for (const target of targets) {
      expect(installationMd).toContain(target);
    }
  });

  it('documents fail-closed SHA256 verification procedures across Linux, macOS, and Windows', () => {
    expect(installationMd).toContain('SHA256SUMS.txt');
    expect(installationMd).toContain('sha256sum --check');
    expect(installationMd).toContain('shasum -a 256');
    expect(installationMd).toContain('Get-FileHash');
    expect(installationMd).toContain('fail-closed');
  });

  it('renders installation markdown via DocViewer without errors', () => {
    render(<DocViewer markdown={installationMd} />);

    expect(screen.getByText('Installation Guide')).toBeInTheDocument();
    expect(screen.getByText('1. Build from Source (Available Now)')).toBeInTheDocument();
    expect(screen.getByText('2. Installer Scripts & Package Managers')).toBeInTheDocument();
    expect(
      screen.getByText('3. Release Archive Target Matrix & SHA256 Verification')
    ).toBeInTheDocument();
  });
});
