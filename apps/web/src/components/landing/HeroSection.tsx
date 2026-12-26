import React, { useState, useRef, useEffect } from 'react';
import { Zap, Copy, Check, ArrowRight, AlertCircle } from 'lucide-react';
import { TacticalButton } from '../ui/TacticalButton';
import { TelemetryBadge } from '../ui/TelemetryBadge';
import { TerminalDemo } from './TerminalDemo';

export interface HeroSectionProps {
  onLaunchPlayground?: () => void;
  onOpenDocs?: () => void;
  terminalSlot?: React.ReactNode;
  className?: string;
}

export const HeroSection: React.FC<HeroSectionProps> = ({
  onLaunchPlayground,
  onOpenDocs,
  terminalSlot,
  className = '',
}) => {
  const [copyState, setCopyState] = useState<'idle' | 'copied' | 'error'>('idle');
  const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const installCmd = 'cargo install --path crates/archon-cli --locked';

  useEffect(() => {
    return () => {
      if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
    };
  }, []);

  const handleCopyInstall = async () => {
    if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
    try {
      if (!navigator?.clipboard?.writeText) {
        throw new Error('Clipboard API unavailable');
      }
      await navigator.clipboard.writeText(installCmd);
      setCopyState('copied');
      copyTimerRef.current = setTimeout(() => setCopyState('idle'), 2000);
    } catch {
      setCopyState('error');
      copyTimerRef.current = setTimeout(() => setCopyState('idle'), 2500);
    }
  };

  return (
    <section
      className={`grid grid-cols-1 lg:grid-cols-12 gap-8 items-start ${className}`}
      data-component="hero-section"
      id="hero"
    >
      {/* Left Column: Mechanical Value Proposition */}
      <div className="lg:col-span-6 space-y-6">
        <div className="space-y-2">
          <div className="font-mono text-xs text-[#FF6B35] tracking-widest font-semibold uppercase flex items-center gap-2">
            <span className="w-2 h-2 rounded-full bg-[#FF6B35] animate-pulse" />
            <span>[ARCHITECTURAL SENTINEL // RUST AST ENGINE]</span>
          </div>
          <div className="flex flex-wrap items-center gap-2 pt-1">
            <TelemetryBadge status="info" size="xs" label="RUST 2021 + TREE-SITTER" />
            <TelemetryBadge status="success" size="xs" dot label="XXH3 INCREMENTAL CACHE" />
            <TelemetryBadge status="neutral" size="xs" label="MIT OR APACHE-2.0" />
          </div>
        </div>

        <div className="space-y-3">
          <h1 className="font-display text-4xl sm:text-5xl lg:text-6xl font-bold tracking-tight text-[#F1F5F9] leading-[1.1]">
            Architectural Guardrails at the Speed of Rust.
          </h1>
          <p className="font-sans text-base sm:text-lg text-[#94A3B8] leading-relaxed max-w-xl">
            Polyglot monorepo boundary enforcement, circular import prevention, and
            blast-radius impact analysis.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-3 pt-2">
          <TacticalButton
            variant="primary"
            size="lg"
            icon={<Zap className="w-4 h-4" />}
            onClick={onLaunchPlayground}
            data-testid="hero-launch-playground"
          >
            Launch Web Playground
          </TacticalButton>

          <TacticalButton
            variant="secondary"
            size="lg"
            icon={<ArrowRight className="w-4 h-4" />}
            onClick={onOpenDocs}
            data-testid="hero-open-docs"
          >
            Architecture Docs
          </TacticalButton>
        </div>

        {/* Instant Install Command with 1-Click Copy */}
        <div className="pt-2">
          <div
            className="p-3 bg-[#060709] border border-[#1E222D] hover:border-[#2D3445] rounded-[6px] shadow-tactile flex items-center justify-between gap-3 transition-colors"
            data-testid="hero-install-box"
          >
            <div className="flex items-center gap-2 font-mono text-xs text-[#94A3B8] overflow-x-auto">
              <span className="text-[#FF6B35] font-bold select-none">$</span>
              <code className="text-[#F1F5F9] font-medium select-all">
                {installCmd}
              </code>
            </div>

            <button
              type="button"
              onClick={handleCopyInstall}
              className={`flex items-center gap-1.5 px-2.5 py-1 rounded-[4px] font-mono text-xs transition-all duration-100 ease-out cursor-pointer select-none shrink-0 border ${
                copyState === 'copied'
                  ? 'bg-[#00E599]/15 border-[#00E599]/40 text-[#00E599]'
                  : copyState === 'error'
                  ? 'bg-[#FF4D4D]/15 border-[#FF4D4D]/40 text-[#FF4D4D]'
                  : 'bg-[#151821] hover:bg-[#1C202C] border-[#1E222D] hover:border-[#2D3445] text-[#94A3B8] hover:text-[#F1F5F9]'
              }`}
              title="Copy install command"
              aria-label="Copy Install Command"
              data-testid="copy-install-btn"
            >
              {copyState === 'copied' ? (
                <>
                  <Check className="w-3.5 h-3.5 text-[#00E599]" />
                  <span className="font-semibold text-[11px]">COPIED</span>
                </>
              ) : copyState === 'error' ? (
                <>
                  <AlertCircle className="w-3.5 h-3.5 text-[#FF4D4D]" />
                  <span className="font-semibold text-[11px]">COPY FAILED</span>
                </>
              ) : (
                <>
                  <Copy className="w-3.5 h-3.5" />
                  <span className="text-[11px]">Copy Install Command</span>
                </>
              )}
            </button>
          </div>
          <div className="flex items-center justify-between px-1 pt-1.5 font-mono text-[10px] text-[#64748B]">
            <span>Build from source with Rust 1.80+ (scripts/install.sh &amp; .ps1 included)</span>
            <span className="text-[#94A3B8]">CLI v1.0.0</span>
          </div>
        </div>

        {/* Key Spec Grid */}
        <div className="grid grid-cols-3 gap-3 pt-2">
          <div className="p-3 bg-[#0E1015] border border-[#1E222D] rounded-[6px]">
            <div className="font-mono text-xs text-[#64748B]">TARGET</div>
            <div className="font-display text-xl font-bold text-[#00E599]">&lt;150ms</div>
            <div className="font-sans text-[11px] text-[#94A3B8]">100k LOC scan</div>
          </div>
          <div className="p-3 bg-[#0E1015] border border-[#1E222D] rounded-[6px]">
            <div className="font-mono text-xs text-[#64748B]">PARSERS</div>
            <div className="font-display text-xl font-bold text-[#F1F5F9]">Polyglot</div>
            <div className="font-sans text-[11px] text-[#94A3B8]">TS, Py, Go, Rust</div>
          </div>
          <div className="p-3 bg-[#0E1015] border border-[#1E222D] rounded-[6px]">
            <div className="font-mono text-xs text-[#64748B]">PLAYGROUND</div>
            <div className="font-display text-xl font-bold text-[#38BDF8]">TS Sim</div>
            <div className="font-sans text-[11px] text-[#94A3B8]">client-side sandbox</div>
          </div>
        </div>
      </div>

      {/* Right Column: Live Interactive Terminal Demo HUD */}
      <div className="lg:col-span-6 w-full">
        {terminalSlot ? terminalSlot : <TerminalDemo autoPlay={false} />}
      </div>
    </section>
  );
};
