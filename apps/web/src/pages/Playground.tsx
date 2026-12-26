import React, { useState, useRef, useEffect } from 'react';
import { Zap, RefreshCw } from 'lucide-react';
import { CommandHeader, TelemetryBadge, TacticalButton } from '../components/ui';
import { useWasmArchon } from '../hooks/useWasmArchon';
import { PresetSelector } from '../components/playground/PresetSelector';
import { EditorPane } from '../components/playground/EditorPane';
import { GraphCanvas } from '../components/playground/GraphCanvas';
import { DiagnosticPanel } from '../components/playground/DiagnosticPanel';

export interface PlaygroundProps {
  initialPresetId?: string;
}

export const Playground: React.FC<PlaygroundProps> = ({
  initialPresetId = 'cleanArchitecture',
}) => {
  const {
    virtualFiles,
    activeFile,
    activePresetId,
    cycles,
    diagnostics,
    selectedNode,
    blastRadius,
    graphData,
    evaluationTimeMs,
    isEvaluating,
    setActiveFile,
    setFileContent,
    addFile,
    removeFile,
    loadPreset,
    selectNode,
    triggerEvaluation,
    applyFacadeFix,
    applyIgnorePragma,
    resetWorkspace,
  } = useWasmArchon(initialPresetId);

  const [highlightedLine, setHighlightedLine] = useState<number | null>(null);
  const highlightTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    return () => {
      if (highlightTimerRef.current) clearTimeout(highlightTimerRef.current);
    };
  }, []);

  useEffect(() => {
    if (initialPresetId && initialPresetId !== activePresetId) {
      loadPreset(initialPresetId);
    }
    // Only react when parent passes a new initialPresetId
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialPresetId]);

  const handleNavigate = (file: string, line: number) => {
    setActiveFile(file);
    setHighlightedLine(line);
    if (highlightTimerRef.current) clearTimeout(highlightTimerRef.current);
    highlightTimerRef.current = setTimeout(() => setHighlightedLine(null), 2500);
  };

  return (
    <div className="space-y-6">
      {/* COMMAND DECK HEADER */}
      <CommandHeader
        as="h1"
        eyebrow="[CLIENT-SIDE TYPESCRIPT SIMULATION // BROWSER SANDBOX]"
        title="Interactive Architectural Playground"
        description="Experiment with Archon config rules, cycle detection, and blast-radius analysis in a client-side TypeScript simulation. For full native Tree-Sitter AST parsing, use the Rust CLI or LSP."
        telemetry={
          <div className="flex items-center gap-2">
            <TelemetryBadge
              status="success"
              size="xs"
              dot
              label={isEvaluating ? 'EVALUATING...' : 'ENGINE READY'}
            />
            <span className="text-[11px] font-mono text-[#64748B]">
              Eval Time: <span className="text-[#00E599] font-bold">{evaluationTimeMs}ms</span>
            </span>
          </div>
        }
        actions={
          <div className="flex items-center gap-2">
            <TacticalButton
              variant="secondary"
              size="sm"
              icon={<RefreshCw className="w-3.5 h-3.5" />}
              onClick={resetWorkspace}
            >
              Reset
            </TacticalButton>
            <TacticalButton
              variant="primary"
              size="sm"
              icon={<Zap className="w-3.5 h-3.5" />}
              onClick={triggerEvaluation}
            >
              Evaluate Rules
            </TacticalButton>
          </div>
        }
      />

      {/* PRESET SELECTOR */}
      <PresetSelector
        activePresetId={activePresetId}
        onSelectPreset={loadPreset}
        onResetWorkspace={resetWorkspace}
      />

      {/* DUAL-PANE WORKSPACE: CODE EDITOR + GRAPH CANVAS */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 min-h-[520px]">
        <div className="lg:col-span-6 flex flex-col h-[520px]">
          <EditorPane
            files={virtualFiles}
            activeFile={activeFile}
            diagnostics={diagnostics}
            highlightedLine={highlightedLine}
            onSelectFile={setActiveFile}
            onChangeContent={setFileContent}
            onAddFile={addFile}
            onRemoveFile={removeFile}
          />
        </div>

        <div className="lg:col-span-6 flex flex-col h-[520px]">
          <GraphCanvas
            graphData={graphData}
            selectedNode={selectedNode}
            blastRadius={blastRadius}
            onSelectNode={selectNode}
          />
        </div>
      </div>

      {/* BOTTOM TELEMETRY DRAWER: ACTIVE DIAGNOSTICS */}
      <DiagnosticPanel
        diagnostics={diagnostics}
        evaluationTimeMs={evaluationTimeMs}
        cyclesCount={cycles.length}
        onNavigate={handleNavigate}
        onApplyFacadeFix={applyFacadeFix}
        onApplyIgnorePragma={applyIgnorePragma}
      />
    </div>
  );
};

export default Playground;
