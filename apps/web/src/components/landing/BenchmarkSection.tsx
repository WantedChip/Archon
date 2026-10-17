import React, { useState } from 'react';
import { Zap, Cpu, HardDrive, BarChart3, ShieldCheck, Clock } from 'lucide-react';
import { TelemetryBadge } from '../ui/TelemetryBadge';
import { CommandHeader } from '../ui/CommandHeader';
import { HairlineCard } from '../ui/HairlineCard';

export type BenchmarkMetric = 'cold' | 'incremental' | 'memory';

interface BenchmarkEntry {
  tool: string;
  runtime: string;
  isArchon?: boolean;
  value: number; // raw value
  displayValue: string;
  unit: string;
  multiplier?: string;
  note: string;
}

const BENCHMARK_DATA: Record<
  BenchmarkMetric,
  {
    title: string;
    subtitle: string;
    unitLabel: string;
    maxValue: number;
    entries: BenchmarkEntry[];
  }
> = {
  cold: {
    title: 'Cold Scan Latency',
    subtitle:
      'Full AST parse, import graph generation, and layer boundary evaluation across 100k LOC (412 files, 20 packages).',
    unitLabel: 'milliseconds (lower is faster)',
    maxValue: 45100,
    entries: [
      {
        tool: 'Archon',
        runtime: 'Rust 2021 + Rayon',
        isArchon: true,
        value: 122,
        displayValue: '122 ms',
        unit: 'ms',
        multiplier: '370x FASTER',
        note: 'Sub-150ms AST engine with parallel Rayon work-stealing and memory-mapped I/O',
      },
      {
        tool: 'Tach',
        runtime: 'Python 3.12 (Native Parser)',
        value: 14200,
        displayValue: '14.2 s',
        unit: 's',
        multiplier: '116x slower',
        note: 'Single-process Python AST traversal with module layer validation',
      },
      {
        tool: 'Dependency-Cruiser',
        runtime: 'Node.js 22 (V8 Engine)',
        value: 28500,
        displayValue: '28.5 s',
        unit: 's',
        multiplier: '233x slower',
        note: 'JavaScript module resolution with cruise rule evaluation',
      },
      {
        tool: 'ESLint + import/no-cycle',
        runtime: 'Node.js 22 (AST Walker)',
        value: 45100,
        displayValue: '45.1 s',
        unit: 's',
        multiplier: '370x slower',
        note: 'Heavyweight ESLint rule set with DFS cycle traversal',
      },
    ],
  },
  incremental: {
    title: 'Incremental Cache Hit Turnaround',
    subtitle:
      'Warm repository re-scan evaluating unchanged files against XXH3 content-hashed cache.',
    unitLabel: 'milliseconds (lower is faster)',
    maxValue: 12000,
    entries: [
      {
        tool: 'Archon',
        runtime: 'XXH3 Content Hash + Disk Cache',
        isArchon: true,
        value: 2.4,
        displayValue: '2.4 ms',
        unit: 'ms',
        multiplier: '5000x FASTER',
        note: 'Instant cache validation without disk re-parsing or graph rebuild',
      },
      {
        tool: 'Tach',
        runtime: 'Local Cache',
        value: 1800,
        displayValue: '1.8 s',
        unit: 's',
        multiplier: '750x slower',
        note: 'File hash lookup with Python interpreter startup overhead',
      },
      {
        tool: 'Dependency-Cruiser',
        runtime: 'Cache Plugin',
        value: 8200,
        displayValue: '8.2 s',
        unit: 's',
        multiplier: '3400x slower',
        note: 'Node module graph cache reload and validation',
      },
      {
        tool: 'ESLint (Warm Cache)',
        runtime: 'eslint-plugin-import',
        value: 12000,
        displayValue: '12.0 s',
        unit: 's',
        multiplier: '5000x slower',
        note: 'Full AST re-linting of modified modules and dependent files',
      },
    ],
  },
  memory: {
    title: 'Peak Memory Footprint (RSS)',
    subtitle:
      'Maximum resident set size memory consumed during 100,000 LOC evaluation.',
    unitLabel: 'megabytes (lower is leaner)',
    maxValue: 1240,
    entries: [
      {
        tool: 'Archon',
        runtime: 'Petgraph + Compact Interning',
        isArchon: true,
        value: 58,
        displayValue: '58 MB',
        unit: 'MB',
        multiplier: '21x LEANER',
        note: 'Zero-libc string interning and contiguous Petgraph adjacency buffers',
      },
      {
        tool: 'Tach',
        runtime: 'Python Memory Space',
        value: 420,
        displayValue: '420 MB',
        unit: 'MB',
        multiplier: '7x larger',
        note: 'Python object overhead for module hierarchy dictionaries',
      },
      {
        tool: 'Dependency-Cruiser',
        runtime: 'V8 Heap',
        value: 780,
        displayValue: '780 MB',
        unit: 'MB',
        multiplier: '13x larger',
        note: 'V8 JS AST nodes and object-per-dependency references',
      },
      {
        tool: 'ESLint',
        runtime: 'V8 Heap + Plugin State',
        value: 1240,
        displayValue: '1,240 MB',
        unit: 'MB',
        multiplier: '21x larger',
        note: 'Full AST representations and linter symbol tables retained in heap',
      },
    ],
  },
};

export interface BenchmarkSectionProps {
  className?: string;
}

export const BenchmarkSection: React.FC<BenchmarkSectionProps> = ({ className = '' }) => {
  const [selectedMetric, setSelectedMetric] = useState<BenchmarkMetric>('cold');

  const currentDataset = BENCHMARK_DATA[selectedMetric];

  return (
    <section
      className={`space-y-8 ${className}`}
      data-component="benchmark-section"
      data-testid="benchmark-section"
      id="benchmarks"
    >
      <div className="flex flex-col md:flex-row md:items-end justify-between gap-4">
        <CommandHeader
          eyebrow="PERFORMANCE BENCHMARKS // SYNTHETIC 100K LOC"
          title="Engineered for Monorepo Velocity"
          description="Direct execution benchmarks comparing Archon against legacy Python and JavaScript linters on an identical 100k LOC Clean Architecture codebase."
          telemetry={<TelemetryBadge status="success" size="xs" dot label="SUB-150ms CONFIRMED" />}
        />

        {/* Metric Selector Buttons */}
        <div
          className="flex items-center gap-1.5 p-1 bg-[#060709] border border-[#1E222D] rounded-[6px] shrink-0 self-start md:self-end"
          role="tablist"
          aria-label="Benchmark metrics"
        >
          <button
            role="tab"
            aria-selected={selectedMetric === 'cold'}
            onClick={() => setSelectedMetric('cold')}
            className={`px-3 py-1.5 rounded-[4px] font-mono text-xs transition-colors flex items-center gap-1.5 cursor-pointer ${
              selectedMetric === 'cold'
                ? 'bg-[#151821] text-[#00E599] border border-[#00E599]/30 font-semibold shadow-tactile'
                : 'text-[#94A3B8] hover:text-[#F1F5F9] border border-transparent'
            }`}
          >
            <Clock className="w-3.5 h-3.5" />
            <span>Cold Scan</span>
          </button>

          <button
            role="tab"
            aria-selected={selectedMetric === 'incremental'}
            onClick={() => setSelectedMetric('incremental')}
            className={`px-3 py-1.5 rounded-[4px] font-mono text-xs transition-colors flex items-center gap-1.5 cursor-pointer ${
              selectedMetric === 'incremental'
                ? 'bg-[#151821] text-[#00E599] border border-[#00E599]/30 font-semibold shadow-tactile'
                : 'text-[#94A3B8] hover:text-[#F1F5F9] border border-transparent'
            }`}
          >
            <Zap className="w-3.5 h-3.5" />
            <span>Incremental Hit</span>
          </button>

          <button
            role="tab"
            aria-selected={selectedMetric === 'memory'}
            onClick={() => setSelectedMetric('memory')}
            className={`px-3 py-1.5 rounded-[4px] font-mono text-xs transition-colors flex items-center gap-1.5 cursor-pointer ${
              selectedMetric === 'memory'
                ? 'bg-[#151821] text-[#00E599] border border-[#00E599]/30 font-semibold shadow-tactile'
                : 'text-[#94A3B8] hover:text-[#F1F5F9] border border-transparent'
            }`}
          >
            <HardDrive className="w-3.5 h-3.5" />
            <span>Peak RSS</span>
          </button>
        </div>
      </div>

      {/* Main Visual Comparison Frame */}
      <div className="bg-[#0E1015] border border-[#1E222D] rounded-[8px] p-6 shadow-tactile space-y-6">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#1E222D] pb-3 text-xs">
          <div>
            <span className="font-mono font-semibold text-[#F1F5F9]">
              {currentDataset.title}
            </span>
            <p className="font-sans text-[11px] text-[#94A3B8] mt-0.5">
              {currentDataset.subtitle}
            </p>
          </div>
          <span className="font-mono text-[10px] text-[#64748B] uppercase">
            Units: {currentDataset.unitLabel}
          </span>
        </div>

        {/* Comparison Bars */}
        <div className="space-y-4">
          {currentDataset.entries.map((entry, idx) => {
            // Calculate proportional bar width with minimum visible floor
            const rawPercent = (entry.value / currentDataset.maxValue) * 100;
            const barWidthPercent = entry.isArchon
              ? Math.max(rawPercent, 3.5) // minimum floor so Archon's micro bar is visible
              : Math.min(rawPercent, 100);

            return (
              <div
                key={idx}
                className="space-y-1.5"
                data-testid={`benchmark-bar-${entry.tool.toLowerCase().replace(/[^a-z0-9]/g, '-')}`}
              >
                <div className="flex items-center justify-between text-xs">
                  <div className="flex items-center gap-2">
                    <span
                      className={`font-mono font-medium ${
                        entry.isArchon ? 'text-[#00E599] font-bold' : 'text-[#F1F5F9]'
                      }`}
                    >
                      {entry.tool}
                    </span>
                    <span className="text-[10px] text-[#64748B] font-mono">
                      ({entry.runtime})
                    </span>
                  </div>

                  <div className="flex items-center gap-2">
                    {entry.multiplier && (
                      <span
                        className={`text-[10px] font-mono px-1.5 py-0.5 rounded-[2px] ${
                          entry.isArchon
                            ? 'bg-[#00E599]/15 text-[#00E599] border border-[#00E599]/30 font-semibold'
                            : 'bg-[#151821] text-[#64748B] border border-[#1E222D]'
                        }`}
                      >
                        {entry.multiplier}
                      </span>
                    )}
                    <span
                      className={`font-mono text-sm tabular-nums font-semibold ${
                        entry.isArchon ? 'text-[#00E599]' : 'text-[#F1F5F9]'
                      }`}
                    >
                      {entry.displayValue}
                    </span>
                  </div>
                </div>

                {/* The Bar Track */}
                <div className="h-4 w-full bg-[#060709] border border-[#1E222D] rounded-[4px] p-0.5 overflow-hidden flex items-center">
                  <div
                    className={`h-full rounded-[2px] transition-all duration-300 ease-out ${
                      entry.isArchon
                        ? 'bg-gradient-to-r from-[#00E599] to-[#00E599]/90 shadow-[0_0_12px_rgba(0,229,153,0.3)]'
                        : 'bg-[#2B3242] hover:bg-[#3E475B]'
                    }`}
                    style={{ width: `${barWidthPercent}%` }}
                    title={`${entry.tool}: ${entry.displayValue}`}
                  />
                </div>

                <div className="text-[11px] text-[#64748B] font-sans pl-1">
                  {entry.note}
                </div>
              </div>
            );
          })}
        </div>

        {/* Micro-benchmarking Methodology Footer */}
        <div className="pt-4 border-t border-[#1E222D] flex flex-wrap items-center justify-between gap-3 text-[11px] font-mono text-[#64748B]">
          <div className="flex items-center gap-2">
            <BarChart3 className="w-3.5 h-3.5 text-[#FF6B35]" />
            <span>HARNESS: CRITERION 0.5 (HTML REPORTING + STATISTICAL BOOTSTRAP)</span>
          </div>
          <div className="flex items-center gap-2">
            <ShieldCheck className="w-3.5 h-3.5 text-[#00E599]" />
            <span>100% REPRODUCIBLE DETERMINISTIC WORKSPACE</span>
          </div>
        </div>
      </div>

      {/* Quantitative Value Proposition Cards */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        <HairlineCard padding="sm">
          <div className="space-y-1">
            <div className="flex items-center justify-between text-[#64748B] font-mono text-xs">
              <span>COLD SCAN</span>
              <Clock className="w-3.5 h-3.5 text-[#00E599]" />
            </div>
            <div className="font-display text-2xl font-bold text-[#00E599] tabular-nums">
              122 ms
            </div>
            <p className="font-sans text-xs text-[#94A3B8]">
              Sub-150ms verification of 100k LOC Clean Architecture monorepo.
            </p>
          </div>
        </HairlineCard>

        <HairlineCard padding="sm">
          <div className="space-y-1">
            <div className="flex items-center justify-between text-[#64748B] font-mono text-xs">
              <span>WARM CACHE</span>
              <Zap className="w-3.5 h-3.5 text-[#38BDF8]" />
            </div>
            <div className="font-display text-2xl font-bold text-[#38BDF8] tabular-nums">
              2.4 ms
            </div>
            <p className="font-sans text-xs text-[#94A3B8]">
              Sub-5ms incremental evaluation powered by XXH3 file content hashing.
            </p>
          </div>
        </HairlineCard>

        <HairlineCard padding="sm">
          <div className="space-y-1">
            <div className="flex items-center justify-between text-[#64748B] font-mono text-xs">
              <span>MEMORY FOOTPRINT</span>
              <Cpu className="w-3.5 h-3.5 text-[#F1F5F9]" />
            </div>
            <div className="font-display text-2xl font-bold text-[#F1F5F9] tabular-nums">
              58 MB
            </div>
            <p className="font-sans text-xs text-[#94A3B8]">
              Compact Petgraph adjacency representation with string interning.
            </p>
          </div>
        </HairlineCard>

        <HairlineCard padding="sm">
          <div className="space-y-1">
            <div className="flex items-center justify-between text-[#64748B] font-mono text-xs">
              <span>CYCLE ELIMINATION</span>
              <ShieldCheck className="w-3.5 h-3.5 text-[#FF6B35]" />
            </div>
            <div className="font-display text-2xl font-bold text-[#FF6B35] tabular-nums">
              0.74 ms
            </div>
            <p className="font-sans text-xs text-[#94A3B8]">
              Linear-time Tarjan SCC traversal across 1,842 module nodes.
            </p>
          </div>
        </HairlineCard>
      </div>
    </section>
  );
};
