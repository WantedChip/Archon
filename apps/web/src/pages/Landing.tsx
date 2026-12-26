import React from 'react';
import {
  Shield,
  Zap,
  ArrowRight,
  Terminal,
  Layers,
  GitBranch,
} from 'lucide-react';
import { HeroSection } from '../components/landing/HeroSection';
import { FeatureGrid } from '../components/landing/FeatureGrid';
import { BenchmarkSection } from '../components/landing/BenchmarkSection';
import { TacticalButton } from '../components/ui/TacticalButton';
import { HairlineCard } from '../components/ui/HairlineCard';
import { TelemetryBadge } from '../components/ui/TelemetryBadge';

export interface LandingProps {
  onLaunchPlayground?: () => void;
  onOpenDocs?: (slug?: string) => void;
  className?: string;
}

export const Landing: React.FC<LandingProps> = ({
  onLaunchPlayground,
  onOpenDocs,
  className = '',
}) => {
  return (
    <div
      className={`space-y-20 py-4 ${className}`}
      data-component="landing-page"
    >
      {/* 1. SENTINEL HERO SECTION (Asymmetric Command Deck) */}
      <HeroSection
        onLaunchPlayground={onLaunchPlayground}
        onOpenDocs={() => onOpenDocs?.('getting-started')}
      />

      {/* 2. ARCHITECTURAL FEATURE SENTINEL GRID */}
      <FeatureGrid onOpenDocs={(slug) => onOpenDocs?.(slug)} />

      {/* 3. PERFORMANCE BENCHMARKS SECTION */}
      <BenchmarkSection />

      {/* 4. THREE-STEP QUICKSTART WORKFLOW */}
      <section className="space-y-6 pt-4 border-t border-[#1E222D]" id="quickstart">
        <div className="flex flex-col sm:flex-row sm:items-end justify-between gap-4">
          <div>
            <div className="font-mono text-xs text-[#FF6B35] tracking-widest font-semibold uppercase">
              [ZERO-FRICTION INTEGRATION]
            </div>
            <h2 className="font-display text-2xl sm:text-3xl font-bold text-[#F1F5F9] mt-1">
              Guarding Your Monorepo in Three Steps
            </h2>
            <p className="font-sans text-sm text-[#94A3B8] max-w-xl mt-1">
              Build the lightweight Rust binary, initialize architectural layer rules, and enforce constraints in CI.
            </p>
          </div>
          <TelemetryBadge status="info" size="xs" label="CLI v1.0.0 READY" />
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-6 font-mono text-xs">
          <HairlineCard padding="md" className="space-y-3">
            <div className="flex items-center justify-between text-[#64748B]">
              <span className="text-[#FF6B35] font-bold">01 / INSTALL</span>
              <Terminal className="w-4 h-4 text-[#FF6B35]" />
            </div>
            <h3 className="font-display text-base font-semibold text-[#F1F5F9]">
              Build Archon CLI
            </h3>
            <p className="font-sans text-xs text-[#94A3B8]">
              Compile from source with Rust 1.80+ or use the repository install scripts once releases are published.
            </p>
            <div className="p-2.5 rounded-[4px] bg-[#060709] border border-[#1E222D] text-[#F1F5F9] select-all overflow-x-auto">
              <code>$ cargo build --release --locked --bin archon</code>
            </div>
          </HairlineCard>

          <HairlineCard padding="md" className="space-y-3">
            <div className="flex items-center justify-between text-[#64748B]">
              <span className="text-[#00E599] font-bold">02 / INITIALIZE</span>
              <Layers className="w-4 h-4 text-[#00E599]" />
            </div>
            <h3 className="font-display text-base font-semibold text-[#F1F5F9]">
              Auto-Scaffold Rules
            </h3>
            <p className="font-sans text-xs text-[#94A3B8]">
              Auto-detects project structure and generates a declarative archon.config.json file.
            </p>
            <div className="p-2.5 rounded-[4px] bg-[#060709] border border-[#1E222D] text-[#F1F5F9] select-all overflow-x-auto">
              <code>$ archon init</code>
            </div>
          </HairlineCard>

          <HairlineCard padding="md" className="space-y-3">
            <div className="flex items-center justify-between text-[#64748B]">
              <span className="text-[#38BDF8] font-bold">03 / ENFORCE</span>
              <GitBranch className="w-4 h-4 text-[#38BDF8]" />
            </div>
            <h3 className="font-display text-base font-semibold text-[#F1F5F9]">
              Run Check in CI
            </h3>
            <p className="font-sans text-xs text-[#94A3B8]">
              Verify layer boundaries and cycles locally, in pre-commit hooks, or on GitHub Actions.
            </p>
            <div className="p-2.5 rounded-[4px] bg-[#060709] border border-[#1E222D] text-[#F1F5F9] select-all overflow-x-auto">
              <code>$ archon check --strict</code>
            </div>
          </HairlineCard>
        </div>
      </section>

      {/* 5. BOTTOM CTA BANNER */}
      <section className="p-8 sm:p-10 rounded-[8px] bg-gradient-to-r from-[#0E1015] via-[#151821] to-[#0E1015] border border-[#2D3445] shadow-tactile relative overflow-hidden">
        <div className="relative z-10 max-w-2xl space-y-4">
          <div className="flex items-center gap-2">
            <Shield className="w-5 h-5 text-[#FF6B35]" />
            <span className="font-mono text-xs text-[#FF6B35] tracking-widest font-semibold uppercase">
              [START EXPLORING IN BROWSER]
            </span>
          </div>

          <h2 className="font-display text-3xl sm:text-4xl font-bold text-[#F1F5F9] tracking-tight">
            Enforce Architectural Integrity in Seconds.
          </h2>

          <p className="font-sans text-base text-[#94A3B8] leading-relaxed">
            Zero installation required to test. Explore Archon&apos;s rule schema, cycle detection, and
            blast-radius visualization in our client-side TypeScript playground simulation.
          </p>

          <div className="flex flex-wrap items-center gap-3 pt-2">
            <TacticalButton
              variant="primary"
              size="lg"
              icon={<Zap className="w-4 h-4" />}
              onClick={onLaunchPlayground}
            >
              Launch Web Playground
            </TacticalButton>

            <TacticalButton
              variant="secondary"
              size="lg"
              icon={<ArrowRight className="w-4 h-4" />}
              onClick={() => onOpenDocs?.('getting-started')}
            >
              Explore Documentation Hub
            </TacticalButton>
          </div>
        </div>

        <div
          className="absolute right-0 top-0 bottom-0 w-1/3 opacity-10 pointer-events-none hidden md:flex items-center justify-center"
          aria-hidden="true"
        >
          <Shield className="w-64 h-64 text-[#FF6B35]" />
        </div>
      </section>
    </div>
  );
};
