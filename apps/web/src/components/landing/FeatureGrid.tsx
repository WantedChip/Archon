import React from 'react';
import {
  Layers,
  GitBranch,
  Activity,
  Terminal,
  ShieldAlert,
  Cpu,
  ArrowRight,
} from 'lucide-react';
import { HairlineCard } from '../ui/HairlineCard';
import { CommandHeader } from '../ui/CommandHeader';
import { TelemetryBadge } from '../ui/TelemetryBadge';

export interface FeatureCardItem {
  id: string;
  eyebrow: string;
  title: string;
  description: string;
  icon: React.ReactNode;
  iconColor: string;
  codeSnippet: string;
  latencyBadge: string;
  badgeStatus: 'success' | 'info' | 'warning' | 'error' | 'neutral';
  glow?: 'none' | 'ember' | 'emerald';
}

const FEATURES: FeatureCardItem[] = [
  {
    id: 'boundaries',
    eyebrow: 'BOUNDARY GOVERNANCE',
    title: 'Strict Layer Boundaries',
    description:
      'Enforce unidirectional dependency rules between Domain, Application, Infrastructure, and UI layers. Block forbidden cross-tier imports at compile-time with zero false positives.',
    icon: <Layers className="w-5 h-5" />,
    iconColor: 'text-[#FF6B35]',
    codeSnippet: 'archon.config.json',
    latencyBadge: '<1ms Evaluation',
    badgeStatus: 'success',
    glow: 'ember',
  },
  {
    id: 'cycles',
    eyebrow: 'CYCLE ELIMINATION',
    title: 'Zero Circular Loops',
    description:
      'Linear-time Tarjan Strongly Connected Components (SCC) algorithm identifies multi-file cyclic import loops and computes exact minimum-weight decoupling cut points.',
    icon: <GitBranch className="w-5 h-5" />,
    iconColor: 'text-[#00E599]',
    codeSnippet: 'Tarjan SCC O(V+E)',
    latencyBadge: '0.74ms on 10k Nodes',
    badgeStatus: 'success',
    glow: 'emerald',
  },
  {
    id: 'blast-radius',
    eyebrow: 'REACHABILITY ANALYSIS',
    title: 'Blast-Radius Reachability',
    description:
      'Trace transitive downstream impacts of changing a function, class, or interface. Know exactly which endpoints, services, and test suites require re-verification before merging.',
    icon: <Activity className="w-5 h-5" />,
    iconColor: 'text-[#38BDF8]',
    codeSnippet: 'archon impact <symbol>',
    latencyBadge: '<5ms Transitive BFS',
    badgeStatus: 'info',
  },
  {
    id: 'lsp',
    eyebrow: 'EDITOR INTEGRATION',
    title: 'Real-Time LSP Squiggles',
    description:
      'In-editor Language Server Protocol daemon with debounced keystroke re-parsing, diagnostic red squiggles, hover dependency matrices, and 1-click AST facade quick-fixes.',
    icon: <Terminal className="w-5 h-5" />,
    iconColor: 'text-[#FBBF24]',
    codeSnippet: 'textDocument/codeAction',
    latencyBadge: '<20ms Debounce',
    badgeStatus: 'warning',
  },
  {
    id: 'baselines',
    eyebrow: 'BROWNFIELD ADOPTION',
    title: 'Zero-Friction Baselines',
    description:
      'Deploy instantaneously across legacy 100k+ LOC codebases. Freeze pre-existing boundary violations into archon.todo.json to unblock CI while strictly preventing net-new debt.',
    icon: <ShieldAlert className="w-5 h-5" />,
    iconColor: 'text-[#FF6B35]',
    codeSnippet: 'archon baseline record',
    latencyBadge: 'Zero CI Breakage',
    badgeStatus: 'neutral',
  },
  {
    id: 'wasm',
    eyebrow: 'SANDBOX COMPUTATION',
    title: 'Client-Side WASM Engine',
    description:
      '100% in-browser zero-libc execution. The full Petgraph graph solver and Tree-Sitter polyglot parsers run client-side in a compact 403KB gzipped WebAssembly bundle.',
    icon: <Cpu className="w-5 h-5" />,
    iconColor: 'text-[#00E599]',
    codeSnippet: 'wasm32-unknown-unknown',
    latencyBadge: '403 KB Gzipped',
    badgeStatus: 'success',
  },
];

export interface FeatureGridProps {
  className?: string;
}

export const FeatureGrid: React.FC<FeatureGridProps> = ({ className = '' }) => {
  return (
    <section
      className={`space-y-8 ${className}`}
      data-component="feature-grid"
      data-testid="feature-grid"
      id="features"
    >
      <CommandHeader
        eyebrow="SENTINEL CAPABILITIES"
        title="Tactical Architectural Enforcement"
        description="Six foundational pillars engineered to govern polyglot enterprise monorepos without sacrificing developer velocity."
      />

      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
        {FEATURES.map((feature) => (
          <HairlineCard
            key={feature.id}
            interactive
            padding="md"
            glow={feature.glow || 'none'}
            data-testid={`feature-card-${feature.id}`}
            className="flex flex-col justify-between"
          >
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <div
                  className={`w-9 h-9 rounded-[4px] bg-[#151821] border border-[#2D3445] flex items-center justify-center ${feature.iconColor}`}
                >
                  {feature.icon}
                </div>
                <TelemetryBadge
                  status={feature.badgeStatus}
                  size="xs"
                  label={feature.latencyBadge}
                />
              </div>

              <div className="space-y-2">
                <span className="font-mono text-[10px] text-[#64748B] uppercase tracking-wider block">
                  [{feature.eyebrow}]
                </span>
                <h3 className="font-display text-lg font-semibold text-[#F1F5F9] tracking-tight">
                  {feature.title}
                </h3>
                <p className="font-sans text-sm text-[#94A3B8] leading-relaxed">
                  {feature.description}
                </p>
              </div>
            </div>

            <div className="pt-6 mt-4 border-t border-[#1E222D] flex items-center justify-between text-xs font-mono">
              <code className="text-[#64748B] px-1.5 py-0.5 rounded-[3px] bg-[#060709] border border-[#1E222D]">
                {feature.codeSnippet}
              </code>
              <span className="text-[#94A3B8] group-hover:text-[#F1F5F9] flex items-center gap-1 text-[11px]">
                <span>Details</span>
                <ArrowRight className="w-3 h-3 text-[#FF6B35]" />
              </span>
            </div>
          </HairlineCard>
        ))}
      </div>
    </section>
  );
};
