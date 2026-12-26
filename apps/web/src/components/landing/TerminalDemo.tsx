import React, { useState, useEffect, useCallback, useRef } from 'react';
import {
  Terminal,
  GitBranch,
  Layers,
  Play,
  Pause,
  SkipForward,
  RotateCcw,
  Sparkles,
  Check,
  Copy,
} from 'lucide-react';
import { MonospaceTabs } from '../ui/MonospaceTabs';
import { TelemetryBadge } from '../ui/TelemetryBadge';
import { TacticalButton } from '../ui/TacticalButton';

export interface TerminalDemoProps {
  className?: string;
  autoPlay?: boolean;
}

interface StepLog {
  title: string;
  unfixedLines: string[];
  fixedLines: string[];
}

const SCAN_STEPS: StepLog[] = [
  {
    title: 'Discovered 412 files across 100k LOC monorepo',
    unfixedLines: [
      '$ archon check --format text --strict',
      '[ARCHON] Initializing polyglot AST scanner (TypeScript, Python, Go, Rust)...',
      '[ARCHON] Content-hashed incremental cache: 412 / 412 files indexed (0.002s)',
    ],
    fixedLines: [
      '$ archon check --format text --strict',
      '[ARCHON] Initializing polyglot AST scanner (TypeScript, Python, Go, Rust)...',
      '[ARCHON] Content-hashed incremental cache: 412 / 412 files indexed (0.002s)',
    ],
  },
  {
    title: 'Constructed Petgraph IR graph',
    unfixedLines: [
      '[ARCHON] Building Petgraph directed dependency graph: 1,842 nodes, 4,912 edges...',
      '[ARCHON] In-memory graph allocation: 1.84ms (zero-libc engine)',
    ],
    fixedLines: [
      '[ARCHON] Building Petgraph directed dependency graph: 1,842 nodes, 4,912 edges...',
      '[ARCHON] In-memory graph allocation: 1.84ms (zero-libc engine)',
    ],
  },
  {
    title: 'Evaluated declarative layer boundaries',
    unfixedLines: [
      '[ARCHON] Evaluating layer boundaries (Clean Architecture v1)...',
      '✔ packages/core/domain/user.ts: allowed',
      '✔ packages/core/application/user_service.ts: allowed',
      '✖ packages/core/domain/order.ts:14:1',
      '  Illegal boundary breach: \'domain\' cannot import from \'infrastructure\'',
      '  Target: packages/core/infrastructure/postgres.ts',
      '  Remediation: Inject repository interface via domain/ports/order_repo.ts',
    ],
    fixedLines: [
      '[ARCHON] Evaluating layer boundaries (Clean Architecture v1)...',
      '✔ packages/core/domain/user.ts: allowed',
      '✔ packages/core/application/user_service.ts: allowed',
      '✔ packages/core/domain/order.ts:14:1: allowed',
      '  Boundary verified: imports decoupled via domain/ports/order_repo.ts',
    ],
  },
  {
    title: 'Tarjan SCC cycle elimination pass',
    unfixedLines: [
      '[ARCHON] Running Tarjan Strongly Connected Components cycle engine...',
      '✔ Zero circular dependency loops detected across 1,842 vertices (0.74ms).',
    ],
    fixedLines: [
      '[ARCHON] Running Tarjan Strongly Connected Components cycle engine...',
      '✔ Zero circular dependency loops detected across 1,842 vertices (0.74ms).',
    ],
  },
  {
    title: 'Execution summary & status report',
    unfixedLines: [
      '',
      '[SUMMARY] 412 files scanned | 1 violation found | 0 cycles | Duration: 122.4ms',
      '[STATUS] FAILED (Strict enforcement active: exit code 1)',
    ],
    fixedLines: [
      '',
      '[SUMMARY] 412 files scanned | 0 violations | 0 cycles | Duration: 121.8ms',
      '[STATUS] PASSED (Clean boundary graph: exit code 0)',
    ],
  },
];

export const TerminalDemo: React.FC<TerminalDemoProps> = ({
  className = '',
  autoPlay = false,
}) => {
  const [activeTab, setActiveTab] = useState<'cli' | 'graph' | 'diff'>('cli');
  const [currentStep, setCurrentStep] = useState(SCAN_STEPS.length - 1);
  const [isPlaying, setIsPlaying] = useState(autoPlay);
  const [isFixed, setIsFixed] = useState(false);
  const [copyState, setCopyState] = useState<'idle' | 'copied' | 'error'>('idle');
  const [isFixingAnimation, setIsFixingAnimation] = useState(false);
  const fixTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    return () => {
      if (fixTimerRef.current) clearTimeout(fixTimerRef.current);
      if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
    };
  }, []);

  // Playback loop
  useEffect(() => {
    if (!isPlaying) return;

    const interval = setInterval(() => {
      setCurrentStep((prev) => {
        if (prev >= SCAN_STEPS.length - 1) {
          setIsPlaying(false);
          return prev;
        }
        return prev + 1;
      });
    }, 900);

    return () => clearInterval(interval);
  }, [isPlaying]);

  const handlePlayPause = () => {
    if (isPlaying) {
      setIsPlaying(false);
    } else {
      if (currentStep >= SCAN_STEPS.length - 1) {
        setCurrentStep(0);
      }
      setIsPlaying(true);
    }
  };

  const handleStepForward = () => {
    setIsPlaying(false);
    setCurrentStep((prev) => Math.min(prev + 1, SCAN_STEPS.length - 1));
  };

  const handleReset = () => {
    setIsPlaying(false);
    setCurrentStep(0);
    setIsFixed(false);
  };

  const handleApplyFix = () => {
    setIsFixingAnimation(true);
    if (fixTimerRef.current) clearTimeout(fixTimerRef.current);
    fixTimerRef.current = setTimeout(() => {
      setIsFixed(true);
      setIsFixingAnimation(false);
      setCurrentStep(SCAN_STEPS.length - 1);
    }, 250);
  };

  const handleRevertFix = () => {
    setIsFixed(false);
    setCurrentStep(SCAN_STEPS.length - 1);
  };

  // Compile output lines up to currentStep
  const visibleLines = SCAN_STEPS.slice(0, currentStep + 1).flatMap((step) =>
    isFixed ? step.fixedLines : step.unfixedLines
  );

  const fullTextOutput = visibleLines.join('\n');

  const handleCopy = async () => {
    if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
    try {
      if (!navigator?.clipboard?.writeText) {
        throw new Error('Clipboard API unavailable');
      }
      await navigator.clipboard.writeText(fullTextOutput);
      setCopyState('copied');
      copyTimerRef.current = setTimeout(() => setCopyState('idle'), 2000);
    } catch {
      setCopyState('error');
      copyTimerRef.current = setTimeout(() => setCopyState('idle'), 2500);
    }
  };

  const formatLine = useCallback((line: string, idx: number) => {
    if (line.startsWith('✔')) {
      return (
        <span key={idx} className="text-[#00E599]">
          {line}
        </span>
      );
    }
    if (line.startsWith('✖') || line.includes('Illegal boundary breach') || line.includes('[STATUS] FAILED')) {
      return (
        <span key={idx} className="text-[#FF4D4D] font-semibold">
          {line}
        </span>
      );
    }
    if (line.includes('[STATUS] PASSED')) {
      return (
        <span key={idx} className="text-[#00E599] font-semibold">
          {line}
        </span>
      );
    }
    if (line.startsWith('[ARCHON]')) {
      return (
        <span key={idx}>
          <span className="text-[#FF6B35] font-semibold">[ARCHON]</span>
          <span className="text-[#F1F5F9]">{line.replace('[ARCHON]', '')}</span>
        </span>
      );
    }
    if (line.startsWith('$')) {
      return (
        <span key={idx}>
          <span className="text-[#FF6B35] font-bold">$ </span>
          <span className="text-[#F1F5F9] font-medium">{line.slice(2)}</span>
        </span>
      );
    }
    if (line.startsWith('[SUMMARY]')) {
      return (
        <span key={idx} className="text-[#38BDF8] font-medium">
          {line}
        </span>
      );
    }
    if (line.includes('Remediation:')) {
      return (
        <span key={idx} className="text-[#FBBF24]">
          {line}
        </span>
      );
    }
    if (line.trim().startsWith('Target:')) {
      return (
        <span key={idx} className="text-[#94A3B8]">
          {line}
        </span>
      );
    }
    return (
      <span key={idx} className="text-[#94A3B8]">
        {line || '\u00A0'}
      </span>
    );
  }, []);

  const petgraphIrCode = `// Archon In-Memory Petgraph Directed IR (100k LOC Snapshot)
digraph ArchonArchitecture {
  graph [bgcolor="#060709" rankdir="TB" fontname="Space Grotesk"];
  node [shape="box" style="filled" fillcolor="#0E1015" color="#1E222D" fontcolor="#F1F5F9" fontname="JetBrains Mono"];
  edge [color="#2D3445" fontcolor="#64748B" fontname="JetBrains Mono" fontsize="10"];

  subgraph cluster_presentation {
    label = "Layer: Presentation / API";
    color = "#1E222D";
    "apps::web::Landing";
    "crates::archon_cli::main";
  }

  subgraph cluster_domain {
    label = "Layer: Domain (Pure Core)";
    color = "#FF6B35";
    "domain::entities::user";
    "domain::entities::order";
    ${isFixed ? '"domain::ports::order_repo";' : ''}
  }

  subgraph cluster_infra {
    label = "Layer: Infrastructure";
    color = "#1E222D";
    "infra::db::postgres";
  }

  ${
    isFixed
      ? '"domain::entities::order" -> "domain::ports::order_repo" [color="#00E599" label="✔ ALLOWED" penwidth=2];\n  "domain::ports::order_repo" -> "infra::db::postgres" [color="#38BDF8" label="PORT INTERFACE" style="dashed"];'
      : '"domain::entities::order" -> "infra::db::postgres" [color="#FF4D4D" label="✖ FORBIDDEN" penwidth=2];'
  }
}`;

  const astDiffCode = isFixed
    ? `// AST Import Refactoring (1-Click Auto-Fix Applied)
- import { PostgresOrderRepository } from '../infrastructure/postgres';
+ import { IOrderRepository } from './ports/order_repo';
  // ✔ [Rule: layer-boundaries] Resolved: Domain decoupled from concrete infrastructure.
  // ✔ Diagnostic cleared: 0 squiggles active in editor.`
    : `// AST Import Extraction (Zero-Libc In-Memory Parser)
+ import { PostgresOrderRepository } from '../infrastructure/postgres';
  // ^^^ [Rule: layer-boundaries] Forbidden import: domain -> infrastructure
  // Remediation:
  // - In-Editor QuickFix: Reroute to public facade/port interface
  // - Or Click 'Apply 1-Click Fix' to decouple automatically`;

  return (
    <div
      className={`rounded-[8px] bg-[#060709] border border-[#1E222D] terminal-rim overflow-hidden font-mono text-xs shadow-tactile ${className}`}
      data-component="terminal-demo"
      data-testid="terminal-demo"
    >
      {/* Top Header / Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 bg-[#0E1015] border-b border-[#1E222D] select-none">
        <div className="flex items-center gap-2">
          {/* Traffic lights */}
          <div className="flex items-center gap-1.5 mr-1" aria-hidden="true">
            <span className="w-2.5 h-2.5 rounded-full bg-[#FF4D4D]/80 inline-block" />
            <span className="w-2.5 h-2.5 rounded-full bg-[#FBBF24]/80 inline-block" />
            <span className="w-2.5 h-2.5 rounded-full bg-[#00E599]/80 inline-block" />
          </div>

          <MonospaceTabs
            tabs={[
              { id: 'cli', label: 'CLI Output', icon: <Terminal className="w-3.5 h-3.5" /> },
              { id: 'graph', label: 'Petgraph IR', icon: <GitBranch className="w-3.5 h-3.5" /> },
              { id: 'diff', label: 'AST Diff', icon: <Layers className="w-3.5 h-3.5" /> },
            ]}
            activeTab={activeTab}
            onChange={(tab) => setActiveTab(tab as 'cli' | 'graph' | 'diff')}
            variant="pill"
          />
        </div>

        <div className="flex items-center gap-2">
          {isFixed ? (
            <TelemetryBadge status="success" size="xs" dot label="0 VIOLATIONS" />
          ) : (
            <TelemetryBadge status="error" size="xs" dot pulse label="1 BREACH" />
          )}

          <button
            onClick={handleCopy}
            className="flex items-center gap-1 px-2 py-1 rounded-[4px] bg-[#151821] hover:bg-[#1C202C] border border-[#1E222D] hover:border-[#2D3445] text-[#94A3B8] hover:text-[#F1F5F9] transition-colors cursor-pointer"
            title="Copy output"
            aria-label="Copy terminal output"
          >
            {copyState === 'copied' ? (
              <>
                <Check className="w-3 h-3 text-[#00E599]" />
                <span className="text-[10px] text-[#00E599] font-medium">COPIED</span>
              </>
            ) : copyState === 'error' ? (
              <span className="text-[10px] text-[#FF4D4D] font-medium">FAILED</span>
            ) : (
              <>
                <Copy className="w-3 h-3" />
                <span className="text-[10px]">COPY</span>
              </>
            )}
          </button>
        </div>
      </div>

      {/* Interactive Playback Control Strip */}
      <div className="flex flex-wrap items-center justify-between gap-2 px-3 py-1.5 bg-[#0A0C10] border-b border-[#1E222D]/80 text-[11px] text-[#94A3B8]">
        <div className="flex items-center gap-1.5">
          <button
            onClick={handlePlayPause}
            className="flex items-center gap-1 px-2 py-0.5 rounded-[3px] bg-[#151821] hover:bg-[#1C202C] border border-[#1E222D] text-[#F1F5F9] transition-colors cursor-pointer"
            aria-label={isPlaying ? 'Pause replay' : 'Play replay'}
          >
            {isPlaying ? (
              <>
                <Pause className="w-3 h-3 text-[#FF6B35]" />
                <span>Pause</span>
              </>
            ) : (
              <>
                <Play className="w-3 h-3 text-[#00E599]" />
                <span>Play</span>
              </>
            )}
          </button>

          <button
            onClick={handleStepForward}
            disabled={currentStep >= SCAN_STEPS.length - 1}
            className="flex items-center gap-1 px-2 py-0.5 rounded-[3px] bg-[#151821] hover:bg-[#1C202C] border border-[#1E222D] text-[#F1F5F9] transition-colors disabled:opacity-40 disabled:pointer-events-none cursor-pointer"
            aria-label="Step forward"
          >
            <SkipForward className="w-3 h-3 text-[#38BDF8]" />
            <span>Step</span>
          </button>

          <button
            onClick={handleReset}
            className="flex items-center gap-1 px-2 py-0.5 rounded-[3px] bg-[#151821] hover:bg-[#1C202C] border border-[#1E222D] text-[#94A3B8] hover:text-[#F1F5F9] transition-colors cursor-pointer"
            aria-label="Reset simulation"
          >
            <RotateCcw className="w-3 h-3" />
            <span>Reset</span>
          </button>

          <span className="ml-2 font-mono text-[10px] text-[#64748B]">
            Step {currentStep + 1}/{SCAN_STEPS.length}: {SCAN_STEPS[currentStep].title}
          </span>
        </div>

        {/* 1-Click Fix Button */}
        <div>
          {isFixed ? (
            <div className="flex items-center gap-2">
              <span className="text-[10px] text-[#00E599] flex items-center gap-1">
                <Check className="w-3 h-3" />
                <span>Decoupled via Port</span>
              </span>
              <button
                onClick={handleRevertFix}
                className="px-2 py-0.5 text-[10px] rounded-[3px] bg-[#151821] hover:bg-[#1C202C] border border-[#2D3445] text-[#94A3B8] hover:text-[#F1F5F9] cursor-pointer"
              >
                Revert
              </button>
            </div>
          ) : (
            <TacticalButton
              variant="primary"
              size="sm"
              icon={<Sparkles className="w-3 h-3" />}
              onClick={handleApplyFix}
              isLoading={isFixingAnimation}
            >
              Apply 1-Click Fix
            </TacticalButton>
          )}
        </div>
      </div>

      {/* Terminal Viewport */}
      <div
        className="p-3 leading-relaxed overflow-x-auto overflow-y-auto"
        style={{ minHeight: '320px', maxHeight: '420px' }}
      >
        {activeTab === 'cli' && (
          <div className="space-y-0.5">
            {visibleLines.map((line, idx) => (
              <div key={idx} className="flex hover:bg-[#151821]/40 transition-colors">
                <span className="w-8 select-none pr-3 text-right text-[#64748B] font-mono text-[11px] tabular-nums shrink-0">
                  {idx + 1}
                </span>
                <div className="font-mono text-xs whitespace-pre break-all pl-1">
                  {formatLine(line, idx)}
                </div>
              </div>
            ))}
            {currentStep < SCAN_STEPS.length - 1 && isPlaying && (
              <div className="flex items-center gap-2 pl-9 pt-1 text-[#FF6B35]">
                <span className="inline-block w-2 h-3.5 bg-[#FF6B35] animate-pulse" />
                <span className="text-[11px] text-[#94A3B8]">evaluating AST graph...</span>
              </div>
            )}
          </div>
        )}

        {activeTab === 'graph' && (
          <pre className="text-xs text-[#94A3B8] whitespace-pre font-mono leading-relaxed pl-2">
            {petgraphIrCode}
          </pre>
        )}

        {activeTab === 'diff' && (
          <pre className="text-xs text-[#94A3B8] whitespace-pre font-mono leading-relaxed pl-2">
            {astDiffCode}
          </pre>
        )}
      </div>

      {/* Bottom Telemetry Status Line */}
      <div className="flex items-center justify-between px-3 py-1.5 bg-[#0E1015] border-t border-[#1E222D] text-[10px] font-mono text-[#64748B] select-none">
        <div className="flex items-center gap-3">
          <span>PARSER: TREE-SITTER ZERO-LIBC</span>
          <span>•</span>
          <span>TARGET: 100K LOC MONOREPO</span>
        </div>
        <div className="flex items-center gap-2">
          <span>THROUGHPUT:</span>
          <span className="text-[#00E599] font-semibold tabular-nums">&gt;800,000 LOC/S</span>
        </div>
      </div>
    </div>
  );
};
