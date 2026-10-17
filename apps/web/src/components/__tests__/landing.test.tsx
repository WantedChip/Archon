import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, act } from '@testing-library/react';
import { HeroSection } from '../landing/HeroSection';
import { TerminalDemo } from '../landing/TerminalDemo';
import { BenchmarkSection } from '../landing/BenchmarkSection';
import { FeatureGrid } from '../landing/FeatureGrid';
import { Landing } from '../../pages/Landing';

describe('Developer Landing Page & Performance Benchmarks (v0.8.2)', () => {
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

      // Eyebrow tag in JetBrains Mono
      expect(
        screen.getByText(/\[ARCHITECTURAL SENTINEL \/\/ SUB-150MS RUST AST ENGINE\]/i)
      ).toBeInTheDocument();

      // Space Grotesk Bold headline
      expect(
        screen.getByRole('heading', {
          name: /Architectural Guardrails at the Speed of Rust/i,
          level: 1,
        })
      ).toBeInTheDocument();

      // Geist subtitle
      expect(
        screen.getByText(
          /Polyglot monorepo boundary enforcement, circular import prevention, and blast-radius impact analysis/i
        )
      ).toBeInTheDocument();
    });

    it('renders key spec telemetry chips', () => {
      render(<HeroSection />);

      expect(screen.getByText('<150ms')).toBeInTheDocument();
      expect(screen.getByText('100k LOC scan')).toBeInTheDocument();
      expect(screen.getByText('Polyglot')).toBeInTheDocument();
      expect(screen.getByText('TS, Py, Go, Rust')).toBeInTheDocument();
      expect(screen.getByText('403 KB')).toBeInTheDocument();
      expect(screen.getByText('gzipped zero-libc')).toBeInTheDocument();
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

      const playgroundBtn = screen.getByTestId('hero-launch-playground');
      fireEvent.click(playgroundBtn);
      expect(handlePlayground).toHaveBeenCalledTimes(1);

      const docsBtn = screen.getByTestId('hero-open-docs');
      fireEvent.click(docsBtn);
      expect(handleDocs).toHaveBeenCalledTimes(1);
    });

    it('copies install command to clipboard and triggers tactical visual confirmation', async () => {
      render(<HeroSection />);

      expect(screen.getByText('cargo install archon-cli')).toBeInTheDocument();

      const copyBtn = screen.getByTestId('copy-install-btn');
      expect(copyBtn).toHaveTextContent(/Copy Install Command/i);

      await act(async () => {
        fireEvent.click(copyBtn);
      });

      expect(writeTextMock).toHaveBeenCalledWith('cargo install archon-cli');
      expect(copyBtn).toHaveTextContent(/COPIED/i);

      // Reverts after 2000ms timer
      act(() => {
        vi.advanceTimersByTime(2100);
      });

      expect(copyBtn).toHaveTextContent(/Copy Install Command/i);
    });
  });

  describe('TerminalDemo Component', () => {
    it('renders terminal output with syntax lines and initial violation detection', () => {
      render(<TerminalDemo autoPlay={false} />);

      expect(screen.getByText(/archon check --format text --strict/i)).toBeInTheDocument();
      expect(
        screen.getByText(/Illegal boundary breach: 'domain' cannot import from 'infrastructure'/i)
      ).toBeInTheDocument();
      expect(
        screen.getByText(/412 files scanned \| 1 violation found \| 0 cycles \| Duration: 122\.4ms/i)
      ).toBeInTheDocument();
      expect(
        screen.getByText(/\[STATUS\] FAILED \(Strict enforcement active: exit code 1\)/i)
      ).toBeInTheDocument();

      // Breach badge is displayed
      expect(screen.getByText('1 BREACH')).toBeInTheDocument();
    });

    it('switches between CLI Output, Petgraph IR, and AST Diff tabs', () => {
      render(<TerminalDemo autoPlay={false} />);

      // Switch to Petgraph IR
      const irTab = screen.getByRole('tab', { name: /petgraph ir/i });
      fireEvent.click(irTab);
      expect(screen.getByText(/digraph ArchonArchitecture/i)).toBeInTheDocument();
      expect(screen.getByText(/cluster_domain/i)).toBeInTheDocument();

      // Switch to AST Diff
      const diffTab = screen.getByRole('tab', { name: /ast diff/i });
      fireEvent.click(diffTab);
      expect(
        screen.getByText(/import \{ PostgresOrderRepository \} from '\.\.\/infrastructure\/postgres'/i)
      ).toBeInTheDocument();

      // Switch back to CLI Output
      const cliTab = screen.getByRole('tab', { name: /cli output/i });
      fireEvent.click(cliTab);
      expect(screen.getByText(/archon check --format text --strict/i)).toBeInTheDocument();
    });

    it('supports step-forward, play/pause, and reset controls', () => {
      render(<TerminalDemo autoPlay={false} />);

      // Reset to beginning
      const resetBtn = screen.getByRole('button', { name: /reset simulation/i });
      fireEvent.click(resetBtn);

      expect(screen.getByText(/Step 1\/5/i)).toBeInTheDocument();

      // Step forward to step 2
      const stepBtn = screen.getByRole('button', { name: /step forward/i });
      fireEvent.click(stepBtn);
      expect(screen.getByText(/Step 2\/5/i)).toBeInTheDocument();

      // Play button starts playback
      const playBtn = screen.getByRole('button', { name: /play replay/i });
      fireEvent.click(playBtn);

      // Fast-forward interval
      act(() => {
        vi.advanceTimersByTime(1000);
      });

      expect(screen.getByText(/Step 3\/5/i)).toBeInTheDocument();
    });

    it('resolves violation on 1-click fix animation and transitions to clean state', () => {
      render(<TerminalDemo autoPlay={false} />);

      const fixBtn = screen.getByRole('button', { name: /apply 1-click fix/i });
      expect(fixBtn).toBeInTheDocument();

      // Click 1-click fix
      fireEvent.click(fixBtn);

      // Advance animation timer
      act(() => {
        vi.advanceTimersByTime(300);
      });

      // Status should update to PASSED
      expect(
        screen.getByText(/\[STATUS\] PASSED \(Clean boundary graph: exit code 0\)/i)
      ).toBeInTheDocument();
      expect(
        screen.getByText(/412 files scanned \| 0 violations \| 0 cycles \| Duration: 121\.8ms/i)
      ).toBeInTheDocument();
      expect(
        screen.getByText(/Boundary verified: imports decoupled via domain\/ports\/order_repo\.ts/i)
      ).toBeInTheDocument();

      // Badge updates to 0 violations
      expect(screen.getByText('0 VIOLATIONS')).toBeInTheDocument();
      expect(screen.getByText('Decoupled via Port')).toBeInTheDocument();

      // Revert button re-arms the violation
      const revertBtn = screen.getByRole('button', { name: /revert/i });
      fireEvent.click(revertBtn);

      expect(screen.getByText('1 BREACH')).toBeInTheDocument();
      expect(screen.getByRole('button', { name: /apply 1-click fix/i })).toBeInTheDocument();
    });

    it('copies terminal code output with feedback', async () => {
      render(<TerminalDemo autoPlay={false} />);

      const copyBtn = screen.getByRole('button', { name: /copy terminal output/i });
      await act(async () => {
        fireEvent.click(copyBtn);
      });

      expect(writeTextMock).toHaveBeenCalled();
      expect(screen.getByText('COPIED')).toBeInTheDocument();

      act(() => {
        vi.advanceTimersByTime(2100);
      });

      expect(screen.queryByText('COPIED')).not.toBeInTheDocument();
    });
  });

  describe('BenchmarkSection Component', () => {
    it('renders comparison bars for Archon, Tach, Dependency-Cruiser, and ESLint', () => {
      render(<BenchmarkSection />);

      expect(screen.getByText(/Engineered for Monorepo Velocity/i)).toBeInTheDocument();
      expect(screen.getByText('SUB-150ms CONFIRMED')).toBeInTheDocument();

      // Tool names
      expect(screen.getByText('Archon')).toBeInTheDocument();
      expect(screen.getByText('Tach')).toBeInTheDocument();
      expect(screen.getByText('Dependency-Cruiser')).toBeInTheDocument();
      expect(screen.getByText('ESLint + import/no-cycle')).toBeInTheDocument();

      // Cold Scan default values
      expect(screen.getAllByText('122 ms').length).toBeGreaterThan(0);
      expect(screen.getByText('370x FASTER')).toBeInTheDocument();
      expect(screen.getByText('14.2 s')).toBeInTheDocument();
      expect(screen.getByText('28.5 s')).toBeInTheDocument();
      expect(screen.getByText('45.1 s')).toBeInTheDocument();
    });

    it('toggles between Cold Scan, Incremental Hit, and Peak Memory RSS metrics', () => {
      render(<BenchmarkSection />);

      // Switch to Incremental Hit
      const incrementalTab = screen.getByRole('tab', { name: /incremental hit/i });
      fireEvent.click(incrementalTab);

      expect(screen.getByText(/Incremental Cache Hit Turnaround/i)).toBeInTheDocument();
      expect(screen.getAllByText('2.4 ms').length).toBeGreaterThan(0);
      expect(screen.getByText('5000x FASTER')).toBeInTheDocument();
      expect(screen.getByText('1.8 s')).toBeInTheDocument();

      // Switch to Peak RSS
      const memoryTab = screen.getByRole('tab', { name: /peak rss/i });
      fireEvent.click(memoryTab);

      expect(screen.getByText(/Peak Memory Footprint \(RSS\)/i)).toBeInTheDocument();
      expect(screen.getAllByText('58 MB').length).toBeGreaterThan(0);
      expect(screen.getByText('21x LEANER')).toBeInTheDocument();
      expect(screen.getByText('420 MB')).toBeInTheDocument();
      expect(screen.getByText('1,240 MB')).toBeInTheDocument();

      // Switch back to Cold Scan
      const coldTab = screen.getByRole('tab', { name: /cold scan/i });
      fireEvent.click(coldTab);
      expect(screen.getByText(/Cold Scan Latency/i)).toBeInTheDocument();
      expect(screen.getAllByText('122 ms').length).toBeGreaterThan(0);
    });

    it('renders methodology and quantitative telemetry cards', () => {
      render(<BenchmarkSection />);

      expect(
        screen.getByText(/HARNESS: CRITERION 0.5 \(HTML REPORTING \+ STATISTICAL BOOTSTRAP\)/i)
      ).toBeInTheDocument();
      expect(
        screen.getByText(/100% REPRODUCIBLE DETERMINISTIC WORKSPACE/i)
      ).toBeInTheDocument();

      // Quantitative cards
      expect(screen.getByText('COLD SCAN')).toBeInTheDocument();
      expect(screen.getByText('WARM CACHE')).toBeInTheDocument();
      expect(screen.getByText('MEMORY FOOTPRINT')).toBeInTheDocument();
      expect(screen.getByText('CYCLE ELIMINATION')).toBeInTheDocument();
    });
  });

  describe('FeatureGrid Component', () => {
    it('renders all 6 tactical sentinel feature cards with design tokens', () => {
      render(<FeatureGrid />);

      expect(screen.getByText('Tactical Architectural Enforcement')).toBeInTheDocument();

      // Card 1: Strict Layer Boundaries
      expect(screen.getByText('Strict Layer Boundaries')).toBeInTheDocument();
      expect(screen.getByText('archon.config.json')).toBeInTheDocument();
      expect(screen.getByText('<1ms Evaluation')).toBeInTheDocument();

      // Card 2: Zero Circular Loops
      expect(screen.getByText('Zero Circular Loops')).toBeInTheDocument();
      expect(screen.getByText('Tarjan SCC O(V+E)')).toBeInTheDocument();
      expect(screen.getByText('0.74ms on 10k Nodes')).toBeInTheDocument();

      // Card 3: Blast-Radius Reachability
      expect(screen.getByText('Blast-Radius Reachability')).toBeInTheDocument();
      expect(screen.getByText('archon impact <symbol>')).toBeInTheDocument();
      expect(screen.getByText('<5ms Transitive BFS')).toBeInTheDocument();

      // Card 4: Real-Time LSP Squiggles
      expect(screen.getByText('Real-Time LSP Squiggles')).toBeInTheDocument();
      expect(screen.getByText('textDocument/codeAction')).toBeInTheDocument();
      expect(screen.getByText('<20ms Debounce')).toBeInTheDocument();

      // Card 5: Zero-Friction Baselines
      expect(screen.getByText('Zero-Friction Baselines')).toBeInTheDocument();
      expect(screen.getByText('archon baseline record')).toBeInTheDocument();
      expect(screen.getByText('Zero CI Breakage')).toBeInTheDocument();

      // Card 6: Client-Side WASM Engine
      expect(screen.getByText('Client-Side WASM Engine')).toBeInTheDocument();
      expect(screen.getByText('wasm32-unknown-unknown')).toBeInTheDocument();
      expect(screen.getByText('403 KB Gzipped')).toBeInTheDocument();
    });
  });

  describe('Landing Page Integration', () => {
    it('assembles all sections into a cohesive layout', () => {
      const handlePlayground = vi.fn();
      const handleDocs = vi.fn();

      render(
        <Landing
          onLaunchPlayground={handlePlayground}
          onOpenDocs={handleDocs}
        />
      );

      // Hero Section
      expect(
        screen.getByRole('heading', {
          name: /Architectural Guardrails at the Speed of Rust/i,
          level: 1,
        })
      ).toBeInTheDocument();

      // Terminal Demo
      expect(screen.getByTestId('terminal-demo')).toBeInTheDocument();

      // Feature Grid
      expect(screen.getByTestId('feature-grid')).toBeInTheDocument();

      // Benchmark Section
      expect(screen.getByTestId('benchmark-section')).toBeInTheDocument();

      // Three-step quickstart
      expect(screen.getByText(/Guarding Your Monorepo in Three Steps/i)).toBeInTheDocument();
      expect(screen.getByText('01 / INSTALL')).toBeInTheDocument();
      expect(screen.getByText('02 / INITIALIZE')).toBeInTheDocument();
      expect(screen.getByText('03 / ENFORCE')).toBeInTheDocument();

      // Bottom CTA Banner
      expect(
        screen.getByText(/Enforce Architectural Integrity in Seconds/i)
      ).toBeInTheDocument();

      // Navigation callbacks from bottom CTA
      const playgroundBtns = screen.getAllByRole('button', {
        name: /Launch Web Playground/i,
      });
      fireEvent.click(playgroundBtns[playgroundBtns.length - 1]);
      expect(handlePlayground).toHaveBeenCalled();

      const docsBtns = screen.getAllByRole('button', {
        name: /Explore Documentation Hub/i,
      });
      fireEvent.click(docsBtns[0]);
      expect(handleDocs).toHaveBeenCalled();
    });
  });
});
