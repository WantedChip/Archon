/**
 * In-Browser Archon Architectural Analysis Engine
 * Full-parity TypeScript implementation of WasmArchon APIs for instant,
 * zero-overhead browser and test execution.
 */

export interface LayerConfig {
  name: string;
  patterns: string[];
}

export interface RuleConfig {
  name: string;
  from: string;
  deny: string[];
  allow?: string[];
  severity?: 'error' | 'warn' | 'info';
  message?: string;
}

export interface CyclesConfig {
  mode?: 'error' | 'warn' | 'off';
  max_depth?: number;
}

export interface ArchonConfig {
  $schema?: string;
  version?: string;
  layers?: LayerConfig[];
  rules?: RuleConfig[];
  cycles?: CyclesConfig;
  require_ignore_reason?: boolean;
}

export interface BoundaryViolation {
  rule_name?: string;
  from_layer: string;
  to_layer: string;
  from_file: string;
  to_file: string;
  line: number;
  column: number;
  severity: 'error' | 'warn' | 'info';
  message: string;
  source_snippet?: string;
}

export interface CycleStep {
  from: string;
  to: string;
  from_file: string;
  to_file: string;
  line: number;
  column: number;
  kind: string;
}

export interface CycleBreakPoint {
  from: string;
  to: string;
  reason: string;
}

export interface DetectedCycle {
  cycle: string[];
  length: number;
  files: string[];
  steps: CycleStep[];
  break_point?: CycleBreakPoint;
  severity: 'error' | 'warn' | 'info';
  message: string;
}

export interface ImpactedNode {
  id: string;
  name: string;
  kind: string;
  layer?: string;
  depth: number;
}

export interface ImpactStatistics {
  direct_consumers_count: number;
  transitive_consumers_count: number;
  affected_files_count: number;
  affected_percentage: number;
}

export interface ImpactReport {
  target: string;
  direct_consumers: ImpactedNode[];
  transitive_consumers: ImpactedNode[];
  statistics: ImpactStatistics;
}

export interface JsonNode {
  id: string;
  name: string;
  kind: string;
  layer?: string;
  file_path?: string;
}

export interface JsonEdge {
  source: string;
  target: string;
  kind: string;
  weight: number;
  is_violation?: boolean;
  is_cycle?: boolean;
}

export interface JsonGraph {
  nodes: JsonNode[];
  edges: JsonEdge[];
  links: JsonEdge[];
}

export interface DiagnosticItem {
  id: string;
  type: 'boundary' | 'cycle' | 'public_api' | 'suppression';
  severity: 'error' | 'warn' | 'info';
  ruleName: string;
  file: string;
  line: number;
  column: number;
  message: string;
  codeSnippet?: string;
  remediation?: string;
  rawViolation?: BoundaryViolation;
  rawCycle?: DetectedCycle;
}

/**
 * Normalizes file path to forward slashes without leading ./
 */
export function normalizePath(path: string): string {
  let norm = path.replace(/\\/g, '/');
  if (norm.startsWith('./')) {
    norm = norm.slice(2);
  }
  return norm;
}

/**
 * Matches a normalized file path against a layer glob pattern
 */
export function matchPattern(pattern: string, path: string): boolean {
  const normPath = normalizePath(path);
  const normPattern = normalizePath(pattern);

  // Exact match
  if (normPath === normPattern) return true;

  // Clean pattern without leading **/ or trailing /**
  const clean = normPattern.replace(/^\*\*\//, '').replace(/\/\*\*$/, '').replace(/\/\*$/, '');

  if (normPath.startsWith(clean + '/') || normPath === clean || normPath.includes('/' + clean + '/')) {
    return true;
  }

  // Regex translation
  const regexStr = '^' + normPattern
    .replace(/\*\*/g, '.*')
    .replace(/(?<!\.)\*/g, '[^/]*')
    .replace(/\?/g, '.') + '$';

  try {
    const re = new RegExp(regexStr);
    return re.test(normPath);
  } catch {
    return false;
  }
}

/**
 * Resolves relative module import specifier against virtual files map
 */
export function resolveImport(
  sourcePath: string,
  specifier: string,
  virtualFiles: Record<string, string>
): string | null {
  const normSource = normalizePath(sourcePath);
  const trimmed = specifier.trim();

  if (!trimmed.startsWith('.')) {
    // Non-relative import or module package
    return null;
  }

  const sourceDir = normSource.includes('/')
    ? normSource.slice(0, normSource.lastIndexOf('/'))
    : '';

  const parts = sourceDir ? sourceDir.split('/') : [];
  const specParts = trimmed.split('/');

  for (const part of specParts) {
    if (part === '.' || part === '') continue;
    if (part === '..') {
      parts.pop();
    } else {
      parts.push(part);
    }
  }

  const resolvedBase = parts.join('/');
  const candidates = [
    resolvedBase,
    `${resolvedBase}.ts`,
    `${resolvedBase}.tsx`,
    `${resolvedBase}.js`,
    `${resolvedBase}.jsx`,
    `${resolvedBase}/index.ts`,
    `${resolvedBase}/index.tsx`,
    `${resolvedBase}/index.js`,
  ];

  for (const candidate of candidates) {
    const normCand = normalizePath(candidate);
    if (normCand in virtualFiles) {
      return normCand;
    }
  }

  return candidates[1]; // Fallback to .ts extension
}

export class ArchonEngine {
  private virtualFiles: Record<string, string> = {};
  private config: ArchonConfig = {};

  constructor() {
    this.virtualFiles = {};
    this.config = {};
  }

  public loadConfig(configJson: string): void {
    try {
      this.config = JSON.parse(configJson);
    } catch (e) {
      throw new Error(`Failed to parse archon.config.json: ${e}`);
    }
  }

  public setFile(path: string, content: string): void {
    const norm = normalizePath(path);
    this.virtualFiles[norm] = content;
  }

  public removeFile(path: string): void {
    const norm = normalizePath(path);
    delete this.virtualFiles[norm];
  }

  public getFiles(): string[] {
    return Object.keys(this.virtualFiles).sort();
  }

  public getFileContent(path: string): string | undefined {
    return this.virtualFiles[normalizePath(path)];
  }

  public clear(): void {
    this.virtualFiles = {};
    this.config = {};
  }

  /**
   * Identifies the architectural layer of a file based on configured layer patterns.
   */
  public getLayerForFile(filePath: string): string | null {
    const norm = normalizePath(filePath);
    if (!this.config.layers) return null;

    for (const layer of this.config.layers) {
      for (const pattern of layer.patterns) {
        if (matchPattern(pattern, norm)) {
          return layer.name;
        }
      }
    }
    return null;
  }

  /**
   * Extracts imported files with line and column numbers.
   */
  public extractImports(filePath: string): { specifier: string; resolved: string | null; line: number; column: number; snippet: string }[] {
    const content = this.virtualFiles[normalizePath(filePath)] || '';
    const lines = content.split('\n');
    const results: { specifier: string; resolved: string | null; line: number; column: number; snippet: string }[] = [];

    // Match both ES imports and dynamic requires
    const importRegex = /(?:import\s+(?:(?:(?:(?:\*\s+as\s+\w+)|(?:\{[^}]*\})|(?:[\w\s,]+))\s+from\s+)?['"]([^'"]+)['"])|import\(['"]([^'"]+)['"]\)|require\(['"]([^'"]+)['"]\))/;

    for (let i = 0; i < lines.length; i++) {
      const lineText = lines[i];
      const trimmed = lineText.trim();
      if (
        trimmed.startsWith('//') ||
        trimmed.startsWith('/*') ||
        trimmed.startsWith('*') ||
        trimmed.startsWith('#')
      ) {
        continue;
      }
      const match = importRegex.exec(lineText);
      if (match) {
        const specifier = match[1] || match[2] || match[3];
        if (specifier) {
          const resolved = resolveImport(filePath, specifier, this.virtualFiles);
          const col = lineText.indexOf(specifier) + 1;
          results.push({
            specifier,
            resolved,
            line: i + 1,
            column: col > 0 ? col : 1,
            snippet: lineText.trim(),
          });
        }
      }
    }

    return results;
  }

  /**
   * Checks if an import line is suppressed by inline pragma.
   */
  private isLineSuppressed(filePath: string, lineIndex: number, ruleName?: string): boolean {
    const content = this.virtualFiles[normalizePath(filePath)] || '';
    const lines = content.split('\n');

    // Check file-level suppression
    for (const line of lines) {
      if (line.includes('archon-ignore-file')) {
        return true;
      }
    }

    // Check current line and previous line
    const checkLines = [lines[lineIndex]];
    if (lineIndex > 0) {
      checkLines.push(lines[lineIndex - 1]);
    }

    for (const line of checkLines) {
      if (!line) continue;
      if (line.includes('archon-ignore-line') || line.includes('archon-ignore-next-line')) {
        if (!ruleName) return true;
        // Check rule-specific ignore: archon-ignore-line [rule-name]
        const pragmaMatch = /archon-ignore(?:-next)?-line\s*(?:\[([^\]]+)\])?/;
        const match = pragmaMatch.exec(line);
        if (match) {
          const specifiedRule = match[1]?.trim();
          if (!specifiedRule || specifiedRule === ruleName) {
            return true;
          }
        }
      }
    }

    return false;
  }

  /**
   * Evaluates layer boundary rules across all virtual files.
   */
  public evaluateRules(): BoundaryViolation[] {
    const violations: BoundaryViolation[] = [];
    if (!this.config.rules || this.config.rules.length === 0) {
      return violations;
    }

    const files = this.getFiles();

    for (const file of files) {
      if (file === 'archon.config.json') continue;
      const fromLayer = this.getLayerForFile(file);
      if (!fromLayer) continue;

      const imports = this.extractImports(file);

      for (const imp of imports) {
        if (!imp.resolved) continue;
        const toLayer = this.getLayerForFile(imp.resolved);
        if (!toLayer) continue;

        // Skip same-layer dependencies
        if (fromLayer === toLayer) continue;

        // Check configured rules for fromLayer
        for (const rule of this.config.rules) {
          if (rule.from === fromLayer) {
            const isDenied = rule.deny && rule.deny.includes(toLayer);
            const isNotAllowed = rule.allow && !rule.allow.includes(toLayer);

            if (isDenied || isNotAllowed) {
              if (this.isLineSuppressed(file, imp.line - 1, rule.name)) {
                continue;
              }

              violations.push({
                rule_name: rule.name,
                from_layer: fromLayer,
                to_layer: toLayer,
                from_file: file,
                to_file: imp.resolved,
                line: imp.line,
                column: imp.column,
                severity: rule.severity || 'error',
                message:
                  rule.message ||
                  `Layer '${fromLayer}' is forbidden from importing layer '${toLayer}'`,
                source_snippet: imp.snippet,
              });
            }
          }
        }
      }
    }

    return violations;
  }

  /**
   * Detects circular dependency loops using Tarjan's Strongly Connected Components algorithm.
   */
  public detectCycles(): DetectedCycle[] {
    const files = this.getFiles().filter((f) => f !== 'archon.config.json');
    const adj = new Map<string, string[]>();
    const importMeta = new Map<string, { line: number; column: number; snippet: string }>();

    for (const f of files) {
      adj.set(f, []);
    }

    for (const file of files) {
      const imps = this.extractImports(file);
      for (const imp of imps) {
        if (imp.resolved && adj.has(imp.resolved)) {
          adj.get(file)?.push(imp.resolved);
          importMeta.set(`${file}->${imp.resolved}`, {
            line: imp.line,
            column: imp.column,
            snippet: imp.snippet,
          });
        }
      }
    }

    // Tarjan's SCC Algorithm
    let index = 0;
    const indices = new Map<string, number>();
    const lowlinks = new Map<string, number>();
    const onStack = new Set<string>();
    const stack: string[] = [];
    const sccs: string[][] = [];

    const strongConnect = (v: string) => {
      indices.set(v, index);
      lowlinks.set(v, index);
      index++;
      stack.push(v);
      onStack.add(v);

      const neighbors = adj.get(v) || [];
      for (const w of neighbors) {
        if (!indices.has(w)) {
          strongConnect(w);
          lowlinks.set(v, Math.min(lowlinks.get(v)!, lowlinks.get(w)!));
        } else if (onStack.has(w)) {
          lowlinks.set(v, Math.min(lowlinks.get(v)!, indices.get(w)!));
        }
      }

      if (lowlinks.get(v) === indices.get(v)) {
        const scc: string[] = [];
        let w: string;
        do {
          w = stack.pop()!;
          onStack.delete(w);
          scc.push(w);
        } while (w !== v);

        if (scc.length > 1 || (neighbors.includes(v) && scc.length === 1)) {
          sccs.push(scc);
        }
      }
    };

    for (const file of files) {
      if (!indices.has(file)) {
        strongConnect(file);
      }
    }

    const detectedCycles: DetectedCycle[] = [];

    for (const scc of sccs) {
      const sccSet = new Set(scc);
      // Reconstruct simple cycle path within SCC via DFS
      const cyclePath: string[] = [];
      const visited = new Set<string>();
      const startNode = scc[0];

      const findCyclePath = (curr: string, path: string[]): boolean => {
        visited.add(curr);
        path.push(curr);

        const neighbors = adj.get(curr) || [];
        for (const next of neighbors) {
          if (!sccSet.has(next)) continue;
          if (next === startNode && path.length >= 2) {
            path.push(startNode);
            return true;
          }
          if (!visited.has(next)) {
            if (findCyclePath(next, path)) return true;
          }
        }

        path.pop();
        visited.delete(curr);
        return false;
      };

      if (findCyclePath(startNode, cyclePath)) {
        const steps: CycleStep[] = [];
        for (let i = 0; i < cyclePath.length - 1; i++) {
          const from = cyclePath[i];
          const to = cyclePath[i + 1];
          const meta = importMeta.get(`${from}->${to}`) || { line: 1, column: 1, snippet: '' };
          steps.push({
            from,
            to,
            from_file: from,
            to_file: to,
            line: meta.line,
            column: meta.column,
            kind: 'Import',
          });
        }

        const lastStep = steps[steps.length - 1];
        const breakPoint: CycleBreakPoint = {
          from: lastStep ? lastStep.from : cyclePath[cyclePath.length - 2],
          to: lastStep ? lastStep.to : startNode,
          reason: 'Decouple cyclical dependency by introducing an interface or extracting shared types',
        };

        detectedCycles.push({
          cycle: cyclePath,
          length: steps.length,
          files: Array.from(new Set(cyclePath.slice(0, -1))),
          steps,
          break_point: breakPoint,
          severity: this.config.cycles?.mode === 'warn' ? 'warn' : 'error',
          message: `Circular dependency detected: ${cyclePath.join(' -> ')}`,
        });
      }
    }

    return detectedCycles;
  }

  /**
   * Computes downstream blast-radius reachability for a target file.
   */
  public computeImpact(targetFile: string): ImpactReport {
    const normTarget = normalizePath(targetFile);
    const files = this.getFiles().filter((f) => f !== 'archon.config.json');

    // Inverted dependency graph: who imports whom
    // reverseAdj: target -> set of files that import target
    const reverseAdj = new Map<string, Set<string>>();
    for (const f of files) {
      reverseAdj.set(f, new Set());
    }

    for (const f of files) {
      const imps = this.extractImports(f);
      for (const imp of imps) {
        if (imp.resolved && reverseAdj.has(imp.resolved)) {
          reverseAdj.get(imp.resolved)?.add(f);
        }
      }
    }

    // BFS to find direct and transitive consumers
    const directConsumers: ImpactedNode[] = [];
    const transitiveConsumers: ImpactedNode[] = [];
    const visited = new Set<string>([normTarget]);

    const queue: { id: string; depth: number }[] = [];

    const immediate = reverseAdj.get(normTarget) || new Set();
    for (const consumer of immediate) {
      if (!visited.has(consumer)) {
        visited.add(consumer);
        const node: ImpactedNode = {
          id: consumer,
          name: consumer.split('/').pop() || consumer,
          kind: 'File',
          layer: this.getLayerForFile(consumer) || undefined,
          depth: 1,
        };
        directConsumers.push(node);
        queue.push({ id: consumer, depth: 1 });
      }
    }

    while (queue.length > 0) {
      const current = queue.shift()!;
      const dependents = reverseAdj.get(current.id) || new Set();
      for (const dep of dependents) {
        if (!visited.has(dep)) {
          visited.add(dep);
          const nextDepth = current.depth + 1;
          const node: ImpactedNode = {
            id: dep,
            name: dep.split('/').pop() || dep,
            kind: 'File',
            layer: this.getLayerForFile(dep) || undefined,
            depth: nextDepth,
          };
          transitiveConsumers.push(node);
          queue.push({ id: dep, depth: nextDepth });
        }
      }
    }

    const totalFiles = files.length || 1;
    const affectedFiles = directConsumers.length + transitiveConsumers.length + 1; // including target

    return {
      target: normTarget,
      direct_consumers: directConsumers,
      transitive_consumers: transitiveConsumers,
      statistics: {
        direct_consumers_count: directConsumers.length,
        transitive_consumers_count: transitiveConsumers.length,
        affected_files_count: affectedFiles,
        affected_percentage: Math.min(100, Math.round((affectedFiles / totalFiles) * 100)),
      },
    };
  }

  /**
   * Exports the directed dependency graph as node-link JSON data.
   */
  public exportGraphJson(): JsonGraph {
    const files = this.getFiles().filter((f) => f !== 'archon.config.json');
    const violations = this.evaluateRules();
    const cycles = this.detectCycles();

    // Map of violating edges: "source->target"
    const violatingEdges = new Set<string>();
    for (const v of violations) {
      violatingEdges.add(`${v.from_file}->${v.to_file}`);
    }

    // Map of cyclic edges: "from->to"
    const cyclicEdges = new Set<string>();
    for (const c of cycles) {
      for (const step of c.steps) {
        cyclicEdges.add(`${step.from}->${step.to}`);
      }
    }

    const nodes: JsonNode[] = files.map((file) => ({
      id: file,
      name: file.split('/').pop() || file,
      kind: 'File',
      layer: this.getLayerForFile(file) || undefined,
      file_path: file,
    }));

    const edges: JsonEdge[] = [];
    const edgeKeySet = new Set<string>();

    for (const file of files) {
      const imps = this.extractImports(file);
      for (const imp of imps) {
        if (imp.resolved) {
          const key = `${file}->${imp.resolved}`;
          if (!edgeKeySet.has(key)) {
            edgeKeySet.add(key);
            edges.push({
              source: file,
              target: imp.resolved,
              kind: 'Import',
              weight: 1,
              is_violation: violatingEdges.has(key),
              is_cycle: cyclicEdges.has(key),
            });
          }
        }
      }
    }

    return {
      nodes,
      edges,
      links: edges,
    };
  }

  /**
   * Generates unified list of diagnostics.
   */
  public getDiagnostics(): DiagnosticItem[] {
    const boundaryViolations = this.evaluateRules();
    const cycles = this.detectCycles();
    const diagnostics: DiagnosticItem[] = [];

    for (let i = 0; i < boundaryViolations.length; i++) {
      const v = boundaryViolations[i];
      diagnostics.push({
        id: `boundary-${i}-${v.from_file}-${v.line}`,
        type: 'boundary',
        severity: v.severity,
        ruleName: v.rule_name || 'layer-boundary-violation',
        file: v.from_file,
        line: v.line,
        column: v.column,
        message: v.message,
        codeSnippet: v.source_snippet,
        remediation: `Remove or decouple import of '${v.to_file}' from '${v.from_file}'. Introduce an inverted dependency port/interface in layer '${v.from_layer}'.`,
        rawViolation: v,
      });
    }

    for (let i = 0; i < cycles.length; i++) {
      const c = cycles[i];
      const primaryStep = c.steps[0] || { from_file: c.files[0] || '', line: 1, column: 1 };
      diagnostics.push({
        id: `cycle-${i}-${c.cycle.join('-')}`,
        type: 'cycle',
        severity: c.severity,
        ruleName: 'circular-dependency',
        file: primaryStep.from_file,
        line: primaryStep.line,
        column: primaryStep.column,
        message: c.message,
        remediation: c.break_point
          ? `Break circular dependency by decoupling '${c.break_point.from}' -> '${c.break_point.to}'.`
          : 'Break circular reference by extracting shared interfaces into a common module.',
        rawCycle: c,
      });
    }

    return diagnostics;
  }
}
