import { useState, useEffect, useRef, useCallback, useMemo } from 'react';
import {
  ArchonEngine,
  BoundaryViolation,
  DetectedCycle,
  DiagnosticItem,
  ImpactReport,
  JsonGraph,
  normalizePath,
} from '../services/archonEngine';
import { getPreset, Preset } from '../data/presets';

export interface UseWasmArchonReturn {
  virtualFiles: Record<string, string>;
  activeFile: string;
  activePresetId: string;
  violations: BoundaryViolation[];
  cycles: DetectedCycle[];
  diagnostics: DiagnosticItem[];
  selectedNode: string | null;
  blastRadius: ImpactReport | null;
  graphData: JsonGraph;
  evaluationTimeMs: number;
  isEvaluating: boolean;
  setActiveFile: (path: string) => void;
  setFileContent: (path: string, content: string) => void;
  addFile: (path: string, content?: string) => void;
  removeFile: (path: string) => void;
  loadPreset: (presetId: string) => void;
  selectNode: (nodeId: string | null) => void;
  triggerEvaluation: () => void;
  applyFacadeFix: (diagnostic: DiagnosticItem) => void;
  applyIgnorePragma: (diagnostic: DiagnosticItem) => void;
  resetWorkspace: () => void;
}

export function useWasmArchon(initialPresetId = 'cleanArchitecture'): UseWasmArchonReturn {
  const engineRef = useRef<ArchonEngine>(new ArchonEngine());
  const [activePresetId, setActivePresetId] = useState<string>(initialPresetId);
  const initialPreset = useMemo(() => getPreset(initialPresetId), [initialPresetId]);

  const [virtualFiles, setVirtualFiles] = useState<Record<string, string>>(initialPreset.files);
  const [activeFile, setActiveFileState] = useState<string>(initialPreset.defaultActiveFile);
  const [selectedNode, setSelectedNode] = useState<string | null>(null);

  const [violations, setViolations] = useState<BoundaryViolation[]>([]);
  const [cycles, setCycles] = useState<DetectedCycle[]>([]);
  const [diagnostics, setDiagnostics] = useState<DiagnosticItem[]>([]);
  const [blastRadius, setBlastRadius] = useState<ImpactReport | null>(null);
  const [graphData, setGraphData] = useState<JsonGraph>({ nodes: [], edges: [], links: [] });
  const [evaluationTimeMs, setEvaluationTimeMs] = useState<number>(0);
  const [isEvaluating, setIsEvaluating] = useState<boolean>(false);

  const debounceTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // Synchronous evaluation worker
  const runEvaluation = useCallback((currentFiles: Record<string, string>, currentSelectedNode: string | null) => {
    setIsEvaluating(true);
    const startTime = performance.now();

    const engine = engineRef.current;
    engine.clear();

    // Load config first if present
    if (currentFiles['archon.config.json']) {
      try {
        engine.loadConfig(currentFiles['archon.config.json']);
      } catch (e) {
        console.warn('Archon config parse error:', e);
      }
    }

    // Ingest all files
    for (const [path, content] of Object.entries(currentFiles)) {
      engine.setFile(path, content);
    }

    // Run rules and graph analysis
    const evaluatedViolations = engine.evaluateRules();
    const detectedCycles = engine.detectCycles();
    const evaluatedDiagnostics = engine.getDiagnostics();
    const exportedGraph = engine.exportGraphJson();

    // Compute blast radius if node is selected
    let computedImpact: ImpactReport | null = null;
    if (currentSelectedNode && currentFiles[currentSelectedNode]) {
      try {
        computedImpact = engine.computeImpact(currentSelectedNode);
      } catch (e) {
        console.warn('Blast radius computation error:', e);
      }
    }

    const duration = Math.max(0.4, Number((performance.now() - startTime).toFixed(2)));

    setViolations(evaluatedViolations);
    setCycles(detectedCycles);
    setDiagnostics(evaluatedDiagnostics);
    setGraphData(exportedGraph);
    setBlastRadius(computedImpact);
    setEvaluationTimeMs(duration);
    setIsEvaluating(false);
  }, []);

  // Debounced evaluation scheduler (100ms)
  const scheduleEvaluation = useCallback(
    (files: Record<string, string>, selNode: string | null, delayMs = 100) => {
      if (debounceTimerRef.current) {
        clearTimeout(debounceTimerRef.current);
      }
      debounceTimerRef.current = setTimeout(() => {
        runEvaluation(files, selNode);
      }, delayMs);
    },
    [runEvaluation]
  );

  // Initial evaluation on mount
  useEffect(() => {
    runEvaluation(virtualFiles, selectedNode);
    return () => {
      if (debounceTimerRef.current) {
        clearTimeout(debounceTimerRef.current);
      }
    };
  }, []); // Run once on mount

  // Load a preset
  const loadPreset = useCallback(
    (presetId: string) => {
      const preset: Preset = getPreset(presetId);
      setActivePresetId(preset.id);
      setVirtualFiles(preset.files);
      setActiveFileState(preset.defaultActiveFile);
      setSelectedNode(null);
      setBlastRadius(null);
      // Run immediately for crisp responsiveness
      runEvaluation(preset.files, null);
    },
    [runEvaluation]
  );

  // Set file content
  const setFileContent = useCallback(
    (path: string, content: string) => {
      const norm = normalizePath(path);
      setVirtualFiles((prev) => {
        const next = { ...prev, [norm]: content };
        scheduleEvaluation(next, selectedNode, 100);
        return next;
      });
    },
    [scheduleEvaluation, selectedNode]
  );

  // Add a new file
  const addFile = useCallback(
    (path: string, content = '') => {
      const norm = normalizePath(path);
      setVirtualFiles((prev) => {
        const next = { ...prev, [norm]: content };
        scheduleEvaluation(next, selectedNode, 50);
        return next;
      });
      setActiveFileState(norm);
    },
    [scheduleEvaluation, selectedNode]
  );

  // Remove a file
  const removeFile = useCallback(
    (path: string) => {
      const norm = normalizePath(path);
      setVirtualFiles((prev) => {
        const next = { ...prev };
        delete next[norm];

        // If we removed the active file, switch to another file
        const remaining = Object.keys(next);
        if (activeFile === norm && remaining.length > 0) {
          setActiveFileState(remaining[0]);
        }

        // If we removed the selected node, reset blast radius
        const nextSelected = selectedNode === norm ? null : selectedNode;
        if (selectedNode === norm) {
          setSelectedNode(null);
        }

        scheduleEvaluation(next, nextSelected, 50);
        return next;
      });
    },
    [activeFile, scheduleEvaluation, selectedNode]
  );

  // Select node for blast-radius computation
  const selectNode = useCallback(
    (nodeId: string | null) => {
      const norm = nodeId ? normalizePath(nodeId) : null;
      setSelectedNode(norm);
      if (norm && virtualFiles[norm]) {
        try {
          const impact = engineRef.current.computeImpact(norm);
          setBlastRadius(impact);
        } catch (e) {
          setBlastRadius(null);
        }
      } else {
        setBlastRadius(null);
      }
    },
    [virtualFiles]
  );

  // Trigger manual evaluation
  const triggerEvaluation = useCallback(() => {
    runEvaluation(virtualFiles, selectedNode);
  }, [runEvaluation, virtualFiles, selectedNode]);

  // Comment out offending import line (demo action; real decoupling requires a port/facade interface)
  const applyFacadeFix = useCallback(
    (diagnostic: DiagnosticItem) => {
      if (!diagnostic.file || !virtualFiles[diagnostic.file]) return;
      const content = virtualFiles[diagnostic.file];
      const lines = content.split('\n');

      if (diagnostic.type === 'boundary') {
        const lineIdx = diagnostic.line - 1;
        if (lineIdx >= 0 && lineIdx < lines.length) {
          const oldLine = lines[lineIdx];
          lines[lineIdx] = `// [Demo] Commented out forbidden import (introduce a port/facade interface in production)\n// ${oldLine}`;
          const updated = lines.join('\n');
          setFileContent(diagnostic.file, updated);
        }
      } else if (diagnostic.type === 'cycle') {
        const cycle = diagnostic.rawCycle;
        if (cycle?.break_point) {
          const bp = cycle.break_point;
          const targetFile = bp.from;
          if (virtualFiles[targetFile]) {
            const fLines = virtualFiles[targetFile].split('\n');
            const targetStep = cycle.steps.find((s) => s.from === bp.from && s.to === bp.to);
            const lineIdx = targetStep ? targetStep.line - 1 : 0;
            if (lineIdx >= 0 && lineIdx < fLines.length) {
              fLines[lineIdx] = `// [Demo] Commented out cyclic import to ${bp.to}\n// ${fLines[lineIdx]}`;
              setFileContent(targetFile, fLines.join('\n'));
            }
          }
        }
      }
    },
    [virtualFiles, setFileContent]
  );

  // Insert standard `archon-ignore-next-line` pragma above the offending line
  const applyIgnorePragma = useCallback(
    (diagnostic: DiagnosticItem) => {
      if (!diagnostic.file || !virtualFiles[diagnostic.file]) return;
      const content = virtualFiles[diagnostic.file];
      const lines = content.split('\n');
      const lineIdx = diagnostic.line - 1;

      if (lineIdx >= 0 && lineIdx < lines.length) {
        const pragma = `// archon-ignore-next-line ${diagnostic.ruleName}: intentional architectural exception`;
        lines.splice(lineIdx, 0, pragma);
        const updated = lines.join('\n');
        setFileContent(diagnostic.file, updated);
      }
    },
    [virtualFiles, setFileContent]
  );

  // Reset workspace to current preset default
  const resetWorkspace = useCallback(() => {
    loadPreset(activePresetId);
  }, [loadPreset, activePresetId]);

  return {
    virtualFiles,
    activeFile,
    activePresetId,
    violations,
    cycles,
    diagnostics,
    selectedNode,
    blastRadius,
    graphData,
    evaluationTimeMs,
    isEvaluating,
    setActiveFile: setActiveFileState,
    setFileContent,
    addFile,
    removeFile,
    loadPreset,
    selectNode,
    triggerEvaluation,
    applyFacadeFix,
    applyIgnorePragma,
    resetWorkspace,
  };
}
