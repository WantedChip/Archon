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
  docSlug: string;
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
      'Enforce unidirectional dependency rules between Domain, Application, Infrastructure, and UI layers. Block forbidden cross-tier imports with zero third-party runtime dependencies.',
    docSlug: 'configuration',
    icon: <Layers className="w-5 h-5" />,
    iconColor: 'text-[#FF6B35]',
    codeSnippet: 'archon.config.json',
    latencyBadge: 'Declarative Rules',
    badgeStatus: 'success',
    glow: 'ember',
  },
  {
    id: 'cycles',
    eyebrow: 'CYCLE ELIMINATION',
    title: 'Zero Circular Loops',
    description:
      'Tarjan Strongly Connected Components (SCC) algorithm identifies multi-file cyclic import loops and computes suggested decoupling break points.',
    docSlug: 'configuration',
    icon: <GitBranch className="w-5 h-5" />,
    iconColor: 'text-[#00E599]',
    codeSnippet: 'Tarjan SCC O(V+E)',
    latencyBadge: 'Cycle Detection',
    badgeStatus: 'success',
    glow: 'emerald',
  },
  {
    id: 'blast-radius',
    eyebrow: 'REACHABILITY ANALYSIS',
    title: 'Blast-Radius Reachability',
    description:
      'Trace transitive downstream impacts of changing a symbol or file. Inspect affected dependents before merging architectural changes.',
    docSlug: 'cli-reference',
    icon: <Activity className="w-5 h-5" />,
    iconColor: 'text-[#38BDF8]',
    codeSnippet: 'archon impact <symbol>',
    latencyBadge: 'Transitive BFS',
    badgeStatus: 'info',
  },
  {
    id: 'lsp',
    eyebrow: 'EDITOR INTEGRATION',
    title: 'Real-Time LSP Diagnostics',
    description:
      'Embedded Language Server Protocol daemon over stdio with live diagnostics, hover context, and quick-fix pragma code actions.',
    docSlug: 'lsp-setup',
    icon: <Terminal className="w-5 h-5" />,
    iconColor: 'text-[#FBBF24]',
    codeSnippet: 'archon lsp',
    latencyBadge: 'Stdio JSON-RPC',
    badgeStatus: 'warning',
  },
  {
    id: 'baselines',
    eyebrow: 'BROWNFIELD ADOPTION',
    title: 'Zero-Friction Baselines',
    description:
      'Deploy across existing codebases. Freeze pre-existing violations into archon.todo.json to unblock CI while preventing new untracked debt.',
    docSlug: 'ci-baseline-migration',
    icon: <ShieldAlert className="w-5 h-5" />,
    iconColor: 'text-[#FF6B35]',
    codeSnippet: 'archon baseline record',
    latencyBadge: 'FNV-1a Fingerprint',
    badgeStatus: 'neutral',
  },
  {
    id: 'wasm',
    eyebrow: 'SANDBOX SIMULATION',
    title: 'Client-Side Sandbox',
    description:
      'Test rules and cycles in the browser via a pure TypeScript simulation engine. The pure-Rust archon-wasm crate is built separately; full Tree-Sitter parsing runs in the native CLI/LSP.',
    docSlug: 'privacy',
    icon: <Cpu className="w-5 h-5" />,
    iconColor: 'text-[#00E599]',
    codeSnippet: 'archon-engine.ts',
    latencyBadge: 'Zero Network Calls',
    badgeStatus: 'success',
  },
];

export interface FeatureGridProps {
  className?: string;
  onOpenDocs?: (slug: string) => void;
}

export const FeatureGrid: React.FC<FeatureGridProps> = ({
  className = '',
  onOpenDocs,
}) => {
  return (
    <section
      className={`space-y-8 ${className}`}
      data-component="feature-grid"
      data-testid="feature-grid"
      id="features"
    >
      <CommandHeader
        as="h2"
        eyebrow="SENTINEL CAPABILITIES"
        title="Tactical Architectural Enforcement"
        description="Six foundational pillars engineered to govern polyglot enterprise monorepos without sacrificing developer velocity."
      />

      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
        {FEATURES.map((feature) => (
          <HairlineCard
            key={feature.id}
            interactive={Boolean(onOpenDocs)}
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
              {onOpenDocs ? (
                <button
                  type="button"
                  onClick={() => onOpenDocs(feature.docSlug)}
                  className="text-[#94A3B8] hover:text-[#F1F5F9] flex items-center gap-1 text-[11px] cursor-pointer focus:outline-none focus-visible:underline"
                  aria-label={`Read documentation for ${feature.title}`}
                >
                  <span>Details</span>
                  <ArrowRight className="w-3 h-3 text-[#FF6B35]" />
                </button>
              ) : (
                <a
                  href={`/docs/${feature.docSlug}`}
                  className="text-[#94A3B8] hover:text-[#F1F5F9] flex items-center gap-1 text-[11px] focus:outline-none focus-visible:underline"
                  aria-label={`Read documentation for ${feature.title}`}
                >
                  <span>Details</span>
                  <ArrowRight className="w-3 h-3 text-[#FF6B35]" />
                </a>
              )}
            </div>
          </HairlineCard>
        ))}
      </div>
    </section>
  );
};
