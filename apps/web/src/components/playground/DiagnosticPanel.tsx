import React, { useState } from 'react';
import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Wrench,
  FileCode,
  ShieldCheck,
  Zap,
} from 'lucide-react';
import { TelemetryBadge } from '../ui/TelemetryBadge';
import { TacticalButton } from '../ui/TacticalButton';
import { DiagnosticItem } from '../../services/archonEngine';

export interface DiagnosticPanelProps {
  diagnostics: DiagnosticItem[];
  evaluationTimeMs: number;
  cyclesCount: number;
  onNavigate: (file: string, line: number) => void;
  onApplyFacadeFix: (diagnostic: DiagnosticItem) => void;
  onApplyIgnorePragma: (diagnostic: DiagnosticItem) => void;
}

export const DiagnosticPanel: React.FC<DiagnosticPanelProps> = ({
  diagnostics,
  evaluationTimeMs,
  cyclesCount,
  onNavigate,
  onApplyFacadeFix,
  onApplyIgnorePragma,
}) => {
  const [collapsed, setCollapsed] = useState<boolean>(false);
  const violationCount = diagnostics.length;

  return (
    <div className="bg-[#0E1015] border border-[#1E222D] rounded-[8px] overflow-hidden shadow-tactile font-mono text-xs">
      {/* DRAWER HEADER (single accessible button; no nested button) */}
      <button
        type="button"
        onClick={() => setCollapsed((prev) => !prev)}
        aria-expanded={!collapsed}
        aria-label={collapsed ? 'Expand diagnostics panel' : 'Collapse diagnostics panel'}
        className="w-full flex items-center justify-between px-4 py-2.5 bg-[#08090C] border-b border-[#1E222D] cursor-pointer select-none hover:bg-[#151821]/40 transition-colors text-left"
      >
        <div className="flex flex-wrap items-center gap-3">
          <div className="flex items-center gap-2">
            {violationCount > 0 ? (
              <AlertTriangle className="w-4 h-4 text-[#FF4D4D]" />
            ) : (
              <ShieldCheck className="w-4 h-4 text-[#00E599]" />
            )}
            <span className="font-semibold text-[#F1F5F9] tracking-wider text-[11px] uppercase">
              ACTIVE ARCHITECTURAL DIAGNOSTICS
            </span>
          </div>

          {violationCount > 0 ? (
            <TelemetryBadge
              status="error"
              size="xs"
              label={`${violationCount} VIOLATION${violationCount > 1 ? 'S' : ''}`}
            />
          ) : (
            <TelemetryBadge status="success" size="xs" dot label="CLEAN • 0 VIOLATIONS" />
          )}

          {cyclesCount > 0 && (
            <TelemetryBadge status="error" size="xs" label={`${cyclesCount} CYCLE LOOP`} />
          )}
        </div>

        <div className="flex items-center gap-4 text-[#64748B] text-[11px]">
          <div className="hidden sm:flex items-center gap-2">
            <span>Eval Time:</span>
            <span className="text-[#00E599] font-bold">{evaluationTimeMs}ms</span>
          </div>
          <span className="p-1 text-[#94A3B8]">
            {collapsed ? <ChevronUp className="w-4 h-4" /> : <ChevronDown className="w-4 h-4" />}
          </span>
        </div>
      </button>

      {/* DRAWER BODY */}
      {!collapsed && (
        <div className="p-3 space-y-3 max-h-80 overflow-y-auto bg-[#060709]">
          {violationCount === 0 ? (
            <div className="p-4 rounded-[6px] bg-[#00E599]/10 border border-[#00E599]/30 flex items-center justify-between">
              <div className="flex items-center gap-3">
                <CheckCircle2 className="w-5 h-5 text-[#00E599]" />
                <div>
                  <div className="text-[#00E599] font-bold text-xs">
                    Architectural Invariants Verified
                  </div>
                  <div className="text-[#94A3B8] text-[11px]">
                    All module boundaries and cycle checks passed in the client-side simulation.
                  </div>
                </div>
              </div>
              <div className="text-[11px] text-[#64748B]">
                Eval Time: <span className="text-[#00E599]">{evaluationTimeMs}ms</span>
              </div>
            </div>
          ) : (
            diagnostics.map((diag) => (
              <div
                key={diag.id}
                className="p-3 rounded-[6px] bg-[#0E1015] border border-[#FF4D4D]/40 space-y-2 hover:border-[#FF4D4D] transition-colors"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <span className="px-1.5 py-0.5 rounded text-[10px] font-bold bg-[#FF4D4D]/20 text-[#FF4D4D] border border-[#FF4D4D]/30">
                      {diag.severity.toUpperCase()}
                    </span>
                    <span className="text-[#F1F5F9] font-semibold">{diag.ruleName}</span>
                  </div>

                  <button
                    type="button"
                    onClick={() => onNavigate(diag.file, diag.line)}
                    className="flex items-center gap-1 text-[11px] text-[#38BDF8] hover:text-[#7DD3FC] hover:underline cursor-pointer"
                    title="Jump to code location"
                  >
                    <FileCode className="w-3.5 h-3.5" />
                    <span>
                      {diag.file}:{diag.line}:{diag.column}
                    </span>
                  </button>
                </div>

                <p className="text-[#94A3B8] text-[11px] leading-relaxed">{diag.message}</p>

                {diag.codeSnippet && (
                  <div className="p-2 rounded bg-[#060709] border border-[#1E222D] text-[11px] text-[#FF4D4D] overflow-x-auto">
                    <code>{diag.codeSnippet}</code>
                  </div>
                )}

                {diag.remediation && (
                  <div className="text-[11px] text-[#FBBF24] bg-[#FBBF24]/10 p-2 rounded border border-[#FBBF24]/20 flex items-start gap-1.5">
                    <Zap className="w-3.5 h-3.5 mt-0.5 shrink-0" />
                    <span>{diag.remediation}</span>
                  </div>
                )}

                <div className="pt-1 flex flex-wrap items-center gap-2">
                  <TacticalButton
                    variant="danger"
                    size="sm"
                    icon={<Wrench className="w-3 h-3" />}
                    onClick={() => onApplyFacadeFix(diag)}
                    title="Comments out the offending import line in this browser demo"
                  >
                    Comment Out Import (Demo)
                  </TacticalButton>
                  <TacticalButton
                    variant="ghost"
                    size="sm"
                    onClick={() => onApplyIgnorePragma(diag)}
                    title="Inserts // archon-ignore-next-line above the offending line"
                  >
                    Add Ignore Pragma
                  </TacticalButton>
                </div>
              </div>
            ))
          )}
        </div>
      )}
    </div>
  );
};
