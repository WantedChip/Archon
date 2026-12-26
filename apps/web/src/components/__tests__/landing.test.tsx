import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, act } from '@testing-library/react';
import { HeroSection } from '../landing/HeroSection';
import { TerminalDemo } from '../landing/TerminalDemo';
import { BenchmarkSection } from '../landing/BenchmarkSection';
import { FeatureGrid } from '../landing/FeatureGrid';
import { Landing } from '../../pages/Landing';

describe('Developer Landing Page & Performance Benchmarks (v1.0.0)', () => {
  let writeTextMock: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    vi.useFakeTimers();
    writeTextMock = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, {
      clipboard: {
        writeText: writeTextMock,
      },
    });
  });

  afterEach(() => {
    vi.clearAllTimers();
    vi.useRealTimers();
  });

  describe('HeroSection Component', () => {
    it('renders the authoritative eyebrow tag, headline, and subtitle', () => {
      render(<HeroSection />);

      expect(
        screen.getByText(/\[ARCHITECTURAL SENTINEL \/\/ RUST AST ENGINE\]/i)
      ).toBeInTheDocument();

      expect(
        screen.getByRole('heading', {
          name: /Architectural Guardrails at the Speed of Rust/i,
          level: 1,
        })
      ).toBeInTheDocument();

      expect(
        screen.getByText(
          /Polyglot monorepo boundary enforcement, circular import prevention, and blast-radius impact analysis/i
        )
      ).toBeInTheDocument();
    });

    it('renders key spec telemetry chips honestly', () => {
      render(<HeroSection />);

      expect(screen.getByText('<150ms')).toBeInTheDocument();
      expect(screen.getByText('100k LOC scan')).toBeInTheDocument();
      expect(screen.getByText('Polyglot')).toBeInTheDocument();
      expect(screen.getByText('TS, Py, Go, Rust')).toBeInTheDocument();
      expect(screen.getByText('TS Sim')).toBeInTheDocument();
      expect(screen.getByText('client-side sandbox')).toBeInTheDocument();
      expect(screen.getByText('CLI v1.0.0')).toBeInTheDocument();
    });

    it('handles action anchor button clicks', () => {
      const handlePlayground = vi.fn();
      const handleDocs = vi.fn();

      render(
        <HeroSection
          onLaunchPlayground={handlePlayground}
          onOpenDocs={handleDocs}
        />
      );

      fireEvent.click(screen.getByTestId('hero-launch-playground'));
      expect(handlePlayground).toHaveBeenCalledTimes(1);

      fireEvent.click(screen.getByTestId('hero-open-docs'));
      expect(handleDocs).toHaveBeenCalledTimes(1);
    });

    it('copies install command to clipboard and shows error on failure', async () => {
      render(<HeroSection />);

      const cmd = 'cargo install --path crates/archon-cli --locked';
      expect(screen.getByText(cmd)).toBeInTheDocument();

      const copyBtn = screen.getByTestId('copy-install-btn');
      await act(async () => {
        fireEvent.click(copyBtn);
      });

      expect(writeTextMock).toHaveBeenCalledWith(cmd);
      expect(copyBtn).toHaveTextContent(/COPIED/i);

      act(() => {
        vi.advanceTimersByTime(2100);
      });
      expect(copyBtn).toHaveTextContent(/Copy Install Command/i);

      // Verify failure does NOT report COPIED
      writeTextMock.mockRejectedValueOnce(new Error('Permission denied'));
      await act(async () => {
        fireEvent.click(copyBtn);
      });
      expect(copyBtn).toHaveTextContent(/COPY FAILED/i);
      expect(copyBtn).not.toHaveTextContent(/COPIED/i);
    });
  });

  describe('TerminalDemo Component', () => {
    it('renders terminal output with syntax lines and initial violation detection', () => {
      render(<TerminalDemo autoPlay={false} />);

      expect(screen.getByText(/archon check --format text --strict/i)).toBeInTheDocument();
      expect(
        screen.getByText(/Illegal boundary breach: 'domain' cannot import from 'infrastructure'/i)
      ).toBeInTheDocument();
      expect(screen.getByText('1 BREACH')).toBeInTheDocument();
    });

    it('switches between CLI Output, Petgraph IR, and AST Diff tabs', () => {
      render(<TerminalDemo autoPlay={false} />);

      fireEvent.click(screen.getByRole('tab', { name: /petgraph ir/i }));
      expect(screen.getByText(/digraph ArchonArchitecture/i)).toBeInTheDocument();

      fireEvent.click(screen.getByRole('tab', { name: /ast diff/i }));
      expect(
        screen.getByText(/import \{ PostgresOrderRepository \} from '\.\.\/infrastructure\/postgres'/i)
      ).toBeInTheDocument();

      fireEvent.click(screen.getByRole('tab', { name: /cli output/i }));
      expect(screen.getByText(/archon check --format text --strict/i)).toBeInTheDocument();
    });

    it('supports step-forward, play/pause, and reset controls', () => {
      render(<TerminalDemo autoPlay={false} />);

      fireEvent.click(screen.getByRole('button', { name: /reset simulation/i }));
      expect(screen.getByText(/Step 1\/5/i)).toBeInTheDocument();

      fireEvent.click(screen.getByRole('button', { name: /step forward/i }));
      expect(screen.getByText(/Step 2\/5/i)).toBeInTheDocument();

      fireEvent.click(screen.getByRole('button', { name: /play replay/i }));
      act(() => {
        vi.advanceTimersByTime(1000);
      });
      expect(screen.getByText(/Step 3\/5/i)).toBeInTheDocument();
    });

    it('resolves violation on 1-click fix animation and transitions to clean state', () => {
      render(<TerminalDemo autoPlay={false} />);

      fireEvent.click(screen.getByRole('button', { name: /apply 1-click fix/i }));
      act(() => {
        vi.advanceTimersByTime(300);
      });

      expect(
        screen.getByText(/\[STATUS\] PASSED \(Clean boundary graph: exit code 0\)/i)
      ).toBeInTheDocument();
      expect(screen.getByText('0 VIOLATIONS')).toBeInTheDocument();
      expect(screen.getByText('Decoupled via Port')).toBeInTheDocument();

      fireEvent.click(screen.getByRole('button', { name: /revert/i }));
      expect(screen.getByText('1 BREACH')).toBeInTheDocument();
    });

    it('copies terminal output and reports failure honestly', async () => {
      render(<TerminalDemo autoPlay={false} />);

      const copyBtn = screen.getByRole('button', { name: /copy terminal output/i });
      await act(async () => {
        fireEvent.click(copyBtn);
      });
      expect(screen.getByText('COPIED')).toBeInTheDocument();

      act(() => {
        vi.advanceTimersByTime(2100);
      });
      expect(screen.queryByText('COPIED')).not.toBeInTheDocument();

      writeTextMock.mockRejectedValueOnce(new Error('Denied'));
      await act(async () => {
        fireEvent.click(copyBtn);
      });
      expect(screen.getByText('FAILED')).toBeInTheDocument();
    });
  });

  describe('BenchmarkSection Component', () => {
    it('renders comparison bars for Archon, Tach, Dependency-Cruiser, and ESLint', () => {
      render(<BenchmarkSection />);

      expect(screen.getByText(/Engineered for Monorepo Velocity/i)).toBeInTheDocument();
      expect(screen.getByText('Archon')).toBeInTheDocument();
      expect(screen.getByText('Tach')).toBeInTheDocument();
      expect(screen.getByText('Dependency-Cruiser')).toBeInTheDocument();
      expect(screen.getByText('ESLint + import/no-cycle')).toBeInTheDocument();
    });

    it('toggles between Cold Scan, Incremental Hit, and Peak Memory RSS metrics', () => {
      render(<BenchmarkSection />);

      fireEvent.click(screen.getByRole('tab', { name: /incremental hit/i }));
      expect(screen.getByText(/Incremental Cache Hit Turnaround/i)).toBeInTheDocument();

      fireEvent.click(screen.getByRole('tab', { name: /peak rss/i }));
      expect(screen.getByText(/Peak Memory Footprint \(RSS\)/i)).toBeInTheDocument();

      fireEvent.click(screen.getByRole('tab', { name: /cold scan/i }));
      expect(screen.getByText(/Cold Scan Latency/i)).toBeInTheDocument();
    });
  });

  describe('FeatureGrid Component', () => {
    it('renders all 6 feature cards with working Details buttons', () => {
      const handleDocs = vi.fn();
      render(<FeatureGrid onOpenDocs={handleDocs} />);

      expect(screen.getByText('Tactical Architectural Enforcement')).toBeInTheDocument();
      expect(screen.getByText('Strict Layer Boundaries')).toBeInTheDocument();
      expect(screen.getByText('Zero Circular Loops')).toBeInTheDocument();
      expect(screen.getByText('Blast-Radius Reachability')).toBeInTheDocument();
      expect(screen.getByText('Real-Time LSP Diagnostics')).toBeInTheDocument();
      expect(screen.getByText('Zero-Friction Baselines')).toBeInTheDocument();
      expect(screen.getByText('Client-Side Sandbox')).toBeInTheDocument();

      fireEvent.click(
        screen.getByRole('button', { name: /Read documentation for Client-Side Sandbox/i })
      );
      expect(handleDocs).toHaveBeenCalledWith('privacy');
    });
  });

  describe('Landing Page Integration', () => {
    it('renders exactly one h1 and valid CLI commands', () => {
      const handlePlayground = vi.fn();
      const handleDocs = vi.fn();

      render(
        <Landing
          onLaunchPlayground={handlePlayground}
          onOpenDocs={handleDocs}
        />
      );

      expect(screen.getAllByRole('heading', { level: 1 })).toHaveLength(1);
      expect(screen.getByText('CLI v1.0.0 READY')).toBeInTheDocument();
      expect(screen.getByText('$ archon init')).toBeInTheDocument();
      expect(screen.queryByText(/--preset clean/)).not.toBeInTheDocument();

      const playgroundBtns = screen.getAllByRole('button', {
        name: /Launch Web Playground/i,
      });
      fireEvent.click(playgroundBtns[playgroundBtns.length - 1]);
      expect(handlePlayground).toHaveBeenCalled();

      const docsBtns = screen.getAllByRole('button', {
        name: /Explore Documentation Hub/i,
      });
      fireEvent.click(docsBtns[0]);
      expect(handleDocs).toHaveBeenCalledWith('getting-started');
    });
  });
});
