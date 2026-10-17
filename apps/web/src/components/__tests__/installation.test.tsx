import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/react';
import { DocViewer } from '../docs/DocViewer';
import { installationMd } from '../../docs';

describe('Installation Documentation (v1.0.1)', () => {
  it('loads installation markdown with comprehensive technical content', () => {
    expect(installationMd).toBeDefined();
    expect(installationMd.length).toBeGreaterThan(500);
  });

  it('documents one-line installation scripts for Shell and PowerShell', () => {
    expect(installationMd).toContain('curl -fsSL https://archon.dev/install.sh | sh');
    expect(installationMd).toContain('irm https://archon.dev/install.ps1 | iex');
  });

  it('documents package managers: Homebrew, Cargo, and NPM', () => {
    expect(installationMd).toContain('brew install archon');
    expect(installationMd).toContain('cargo install archon-cli --locked');
    expect(installationMd).toContain('npm install -g @wantedchip/archon');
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

  it('documents SHA256 verification procedures across Linux, macOS, and Windows', () => {
    expect(installationMd).toContain('SHA256SUMS.txt');
    expect(installationMd).toContain('sha256sum --check');
    expect(installationMd).toContain('shasum -a 256');
    expect(installationMd).toContain('Get-FileHash');
  });

  it('renders installation markdown via DocViewer without errors', () => {
    render(<DocViewer markdown={installationMd} />);

    expect(screen.getByText('Installation Guide')).toBeInTheDocument();
    expect(screen.getByText('1. Quick Install (One-Line Script)')).toBeInTheDocument();
    expect(screen.getByText('2. Package Managers')).toBeInTheDocument();
    expect(screen.getByText('3. Direct Binary Download & SHA256 Verification')).toBeInTheDocument();

    expect(screen.getByText('Supported Tier-1 Targets')).toBeInTheDocument();
  });
});
