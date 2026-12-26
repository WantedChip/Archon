/**
 * Client-Side TypeScript Simulation Engine
 * Pure-TypeScript browser simulation matching the Archon Rust configuration schema
 * (`archon-core::config::schema`) for the interactive web playground.
 *
 * Note: The full native AST engine uses Rust + Tree-Sitter in `archon-cli`/`archon-lsp`,
 * and the pure-Rust `archon-wasm` crate is built separately.
 */

export type RuleSeverity = 'error' | 'warn' | 'info' | 'off';
export type RuleMode = 'allow' | 'deny';

export interface LayerConfig {
  name: string;
  patterns: string[];
  description?: string;
  facade?: string;
  allowed_dependencies?: string[];
  parent?: string;
}

export interface RuleConfig {
  name?: string;
  from: string;
  allow?: string[];
  deny?: string[];
  to?: string;
  mode?: RuleMode;
  severity?: RuleSeverity;
  message?: string;
}

export interface CyclesConfig {
  enabled?: boolean;
  severity?: RuleSeverity;
  max_depth?: number | null;
  ignore_type_only?: boolean;
}

export interface PublicApiConfig {
  enabled?: boolean;
  severity?: RuleSeverity;
  entry_points?: string[];
  enforce_layer_facades?: boolean;
}

export interface BaselineConfig {
  enabled?: boolean;
  path?: string;
  fail_on_untracked?: boolean;
}

export interface ArchonConfig {
  $schema?: string;
  version?: string;
  root?: string;
  ignore?: string[];
  layers?: LayerConfig[];
  rules?: RuleConfig[];
  cycles?: CyclesConfig;
  public_api?: PublicApiConfig;
  baseline?: BaselineConfig;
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

export interface ExtractedImport {
  specifier: string;
  resolved: string | null;
  line: number;
  column: number;
  snippet: string;
  isTypeOnly: boolean;
  isReexport: boolean;
}

/**
 * Normalizes file path to forward slashes without leading ./ or redundant slashes.
 */
export function normalizePath(path: string): string {
  let norm = path.replace(/\\/g, '/');
  while (norm.startsWith('./')) {
    norm = norm.slice(2);
  }
  norm = norm.replace(/\/+/g, '/');
  return norm;
}

/**
 * Escapes regex metacharacters except glob tokens (*, ?).
 */
function escapeRegexChar(ch: string): string {
  return ch.replace(/[.+^${}()|[\]\\]/g, '\\$&');
}

/**
 * Translates a glob pattern into an anchored RegExp without substring matching.
 * Supports `**`, `**\/`, `*`, and `?` while escaping literal `.` and regex metacharacters.
 */
function globToRegExp(pattern: string): RegExp {
  const norm = normalizePath(pattern);
  let out = '^';
  let i = 0;

  while (i < norm.length) {
    const ch = norm[i];
    if (ch === '*') {
      if (norm[i + 1] === '*') {
        if (norm[i + 2] === '/') {
          // `**/` matches zero or more leading directory segments
          out += '(?:.*/)?';
          i += 3;
        } else {
          // `**` matches any sequence including path separators
          out += '.*';
          i += 2;
        }
      } else {
        // `*` matches any non-slash characters
        out += '[^/]*';
        i += 1;
      }
    } else if (ch === '?') {
      out += '[^/]';
      i += 1;
    } else {
      out += escapeRegexChar(ch);
      i += 1;
    }
  }

  out += '$';
  return new RegExp(out);
}

/**
 * Matches a normalized file path against a layer glob pattern.
 */
export function matchPattern(pattern: string, path: string): boolean {
  const normPath = normalizePath(path);
  const normPattern = normalizePath(pattern);

  if (normPath === normPattern) return true;

  try {
    return globToRegExp(normPattern).test(normPath);
  } catch {
    return false;
  }
}

/**
 * Resolves relative module import specifier against virtual files map.
 */
export function resolveImport(
  sourcePath: string,
  specifier: string,
  virtualFiles: Record<string, string>
): string | null {
  const normSource = normalizePath(sourcePath);
  const trimmed = specifier.trim();

  if (!trimmed.startsWith('.')) {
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

  return `${resolvedBase}.ts`;
}

/**
 * Strips JS/TS comments while preserving line breaks and character indices
 * so import positions map back accurately to original source lines.
 */
function stripCommentsPreservingOffsets(source: string): string {
  const chars = source.split('');
  let i = 0;
  let inSingle = false;
  let inDouble = false;
  let inTemplate = false;

  while (i < chars.length) {
    const ch = chars[i];
    const next = chars[i + 1];

    if (inSingle) {
      if (ch === '\\') {
        i += 2;
        continue;
      }
      if (ch === "'") inSingle = false;
      i += 1;
      continue;
    }
    if (inDouble) {
      if (ch === '\\') {
        i += 2;
        continue;
      }
      if (ch === '"') inDouble = false;
      i += 1;
      continue;
    }
    if (inTemplate) {
      if (ch === '\\') {
        i += 2;
        continue;
      }
      if (ch === '`') inTemplate = false;
      i += 1;
      continue;
    }

    if (ch === '/' && next === '/') {
      while (i < chars.length && chars[i] !== '\n') {
        chars[i] = ' ';
        i += 1;
      }
      continue;
    }
    if (ch === '/' && next === '*') {
      chars[i] = ' ';
      chars[i + 1] = ' ';
      i += 2;
      while (i < chars.length) {
        if (chars[i] === '*' && chars[i + 1] === '/') {
          chars[i] = ' ';
          chars[i + 1] = ' ';
          i += 2;
          break;
        }
        if (chars[i] !== '\n') chars[i] = ' ';
        i += 1;
      }
      continue;
    }

    if (ch === "'") inSingle = true;
    else if (ch === '"') inDouble = true;
    else if (ch === '`') inTemplate = true;
    i += 1;
  }

  return chars.join('');
}

function offsetToLineCol(source: string, offset: number): { line: number; column: number } {
  let line = 1;
  let lastNewline = -1;
  for (let i = 0; i < offset && i < source.length; i++) {
    if (source[i] === '\n') {
      line += 1;
      lastNewline = i;
    }
  }
  return { line, column: offset - lastNewline };
}

interface ParsedDirective {
  kind: 'file' | 'next-line' | 'line';
  rules: string[];
  reason: string | null;
}

const DIRECTIVE_KEYWORDS: { keyword: string; kind: 'file' | 'next-line' | 'line' }[] = [
  { keyword: 'archon-ignore-next-line', kind: 'next-line' },
  { keyword: 'archon_ignore_next_line', kind: 'next-line' },
  { keyword: 'archon-ignore-file', kind: 'file' },
  { keyword: 'archon_ignore_file', kind: 'file' },
  { keyword: 'archon-ignore-line', kind: 'line' },
  { keyword: 'archon_ignore_line', kind: 'line' },
  { keyword: 'archon-ignore', kind: 'line' },
  { keyword: 'archon_ignore', kind: 'line' },
];

function parseRuleList(raw: string): string[] {
  return raw
    .split(',')
    .map((token) => token.trim().replace(/^[[(]+|[\])]+$/g, '').trim())
    .filter((token) => token.length > 0 && token !== '*' && token.toLowerCase() !== 'all');
}

function parseDirectivePayload(payload: string): { rules: string[]; reason: string | null } {
  const trimmed = payload.replace(/\*\/\s*$/, '').trim();
  if (!trimmed) return { rules: [], reason: null };

  if (trimmed.startsWith(':')) {
    const reason = trimmed.slice(1).trim();
    return { rules: [], reason: reason || null };
  }
  if (trimmed.startsWith('--')) {
    const reason = trimmed.slice(2).trim();
    return { rules: [], reason: reason || null };
  }

  // Only treat `:` or `--` as rule/reason delimiter when it occurs before whitespace inside rule list
  const colonIdx = trimmed.indexOf(':');
  const firstWsIdx = trimmed.search(/\s/);
  if (colonIdx > 0 && (firstWsIdx === -1 || colonIdx < firstWsIdx)) {
    const rulePart = trimmed.slice(0, colonIdx);
    const reasonPart = trimmed.slice(colonIdx + 1).trim();
    return { rules: parseRuleList(rulePart), reason: reasonPart || null };
  }

  const dashIdx = trimmed.indexOf('--');
  if (dashIdx > 0) {
    const rulePart = trimmed.slice(0, dashIdx);
    const reasonPart = trimmed.slice(dashIdx + 2).trim();
    return { rules: parseRuleList(rulePart), reason: reasonPart || null };
  }

  if (firstWsIdx > 0) {
    const firstToken = trimmed.slice(0, firstWsIdx).trim();
    const rest = trimmed.slice(firstWsIdx).trim();
    if (firstToken === '*' || firstToken.toLowerCase() === 'all') {
      return { rules: [], reason: rest || null };
    }
    return { rules: parseRuleList(firstToken), reason: rest || null };
  }

  return { rules: parseRuleList(trimmed), reason: null };
}

function findDirectiveOnLine(line: string): ParsedDirective | null {
  for (const { keyword, kind } of DIRECTIVE_KEYWORDS) {
    const idx = line.indexOf(keyword);
    if (idx === -1) continue;
    const prefix = line.slice(0, idx);
    const isComment =
      prefix.includes('//') ||
      prefix.includes('#') ||
      prefix.includes('/*') ||
      prefix.trim().length === 0;
    if (!isComment) continue;
    const after = line.slice(idx + keyword.length);
    if (after.length > 0 && /[a-zA-Z0-9_-]/.test(after[0])) continue;
    const { rules, reason } = parseDirectivePayload(after);
    return { kind, rules, reason };
  }
  return null;
}

function directiveMatchesRule(directive: ParsedDirective, ruleName?: string): boolean {
  if (directive.rules.length === 0) return true;
  if (!ruleName) return true;
  const target = ruleName.toLowerCase();
  return directive.rules.some((r) => r.toLowerCase() === target);
}

function canonicalizeCycle(cycleNodes: string[]): string {
  // cycleNodes does not repeat the start node
  if (cycleNodes.length === 0) return '';
  let best = cycleNodes.join('->');
  for (let i = 1; i < cycleNodes.length; i++) {
    const rotated = [...cycleNodes.slice(i), ...cycleNodes.slice(0, i)].join('->');
    if (rotated < best) best = rotated;
  }
  return best;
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
   * Extracts imports, re-exports, dynamic imports, and require calls with accurate
   * line/column coordinates, supporting multi-line statements and multiple imports per line.
   */
  public extractImports(filePath: string): ExtractedImport[] {
    const content = this.virtualFiles[normalizePath(filePath)] || '';
    const stripped = stripCommentsPreservingOffsets(content);
    const originalLines = content.split('\n');
    const results: ExtractedImport[] = [];
    const seenOffsets = new Set<number>();

    const pushMatch = (
      specifier: string,
      specOffset: number,
      isTypeOnly: boolean,
      isReexport: boolean
    ) => {
      if (!specifier || seenOffsets.has(specOffset)) return;
      seenOffsets.add(specOffset);
      const { line, column } = offsetToLineCol(content, specOffset);
      results.push({
        specifier,
        resolved: resolveImport(filePath, specifier, this.virtualFiles),
        line,
        column,
        snippet: (originalLines[line - 1] || '').trim(),
        isTypeOnly,
        isReexport,
      });
    };

    // 1. ES static import statements (supports multi-line braces, default + named, namespace, type-only)
    const staticImportRe =
      /\bimport\s+(type\s+)?(?:(?:\*\s+as\s+\w+|\{[\s\S]*?\}|[\w$]+(?:\s*,\s*(?:\{[\s\S]*?\}|\*\s+as\s+\w+))?)\s+from\s+)?(['"])([^'"]+)\2/g;
    let m: RegExpExecArray | null;
    while ((m = staticImportRe.exec(stripped)) !== null) {
      const isTypeOnly = Boolean(m[1]);
      const specifier = m[3];
      const specOffset = m.index + m[0].lastIndexOf(specifier);
      pushMatch(specifier, specOffset, isTypeOnly, false);
    }

    // 2. ES re-export statements: export [type] { ... } from '...' or export [type] * [as X] from '...'
    const reexportRe =
      /\bexport\s+(type\s+)?(?:\*(?:\s+as\s+[\w$]+)?|\{[\s\S]*?\})\s+from\s+(['"])([^'"]+)\2/g;
    while ((m = reexportRe.exec(stripped)) !== null) {
      const isTypeOnly = Boolean(m[1]);
      const specifier = m[3];
      const specOffset = m.index + m[0].lastIndexOf(specifier);
      pushMatch(specifier, specOffset, isTypeOnly, true);
    }

    // 3. Dynamic import('...')
    const dynamicImportRe = /\bimport\s*\(\s*(['"])([^'"]+)\1\s*\)/g;
    while ((m = dynamicImportRe.exec(stripped)) !== null) {
      const specifier = m[2];
      const specOffset = m.index + m[0].lastIndexOf(specifier);
      pushMatch(specifier, specOffset, false, false);
    }

    // 4. CommonJS require('...')
    const requireRe = /\brequire\s*\(\s*(['"])([^'"]+)\1\s*\)/g;
    while ((m = requireRe.exec(stripped)) !== null) {
      const specifier = m[2];
      const specOffset = m.index + m[0].lastIndexOf(specifier);
      pushMatch(specifier, specOffset, false, false);
    }

    results.sort((a, b) => a.line - b.line || a.column - b.column);
    return results;
  }

  /**
   * Checks if an import line is suppressed by inline or file-level pragmas.
   * Respects rule filters on `archon-ignore-file`, `archon-ignore-next-line`, and `archon-ignore-line`.
   */
  private isLineSuppressed(filePath: string, lineIndex: number, ruleName?: string): boolean {
    const content = this.virtualFiles[normalizePath(filePath)] || '';
    const lines = content.split('\n');

    // File-level directives
    for (const line of lines) {
      const dir = findDirectiveOnLine(line);
      if (dir && dir.kind === 'file' && directiveMatchesRule(dir, ruleName)) {
        return true;
      }
    }

    // Same-line directives (`archon-ignore-line` / `archon-ignore`)
    const currentLine = lines[lineIndex];
    if (currentLine) {
      const dir = findDirectiveOnLine(currentLine);
      if (dir && dir.kind === 'line' && directiveMatchesRule(dir, ruleName)) {
        return true;
      }
    }

    // Previous-line directives (`archon-ignore-next-line` only)
    if (lineIndex > 0) {
      const prevLine = lines[lineIndex - 1];
      if (prevLine) {
        const dir = findDirectiveOnLine(prevLine);
        if (dir && dir.kind === 'next-line' && directiveMatchesRule(dir, ruleName)) {
          return true;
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
    const rules = this.config.rules || [];
    const layers = this.config.layers || [];
    if (rules.length === 0 && !layers.some((l) => l.allowed_dependencies && l.allowed_dependencies.length > 0)) {
      return violations;
    }

    const files = this.getFiles();

    for (const file of files) {
      if (file === 'archon.config.json') continue;
      const fromLayer = this.getLayerForFile(file);
      if (!fromLayer) continue;
      const fromLayerDef = layers.find((l) => l.name === fromLayer);

      const imports = this.extractImports(file);

      for (const imp of imports) {
        if (!imp.resolved) continue;
        const toLayer = this.getLayerForFile(imp.resolved);
        if (!toLayer || fromLayer === toLayer) continue;

        // Layer-level allowed_dependencies check
        if (
          fromLayerDef?.allowed_dependencies &&
          fromLayerDef.allowed_dependencies.length > 0 &&
          !fromLayerDef.allowed_dependencies.includes(toLayer)
        ) {
          const ruleName = `${fromLayer}-allowed-dependencies`;
          if (!this.isLineSuppressed(file, imp.line - 1, ruleName)) {
            violations.push({
              rule_name: ruleName,
              from_layer: fromLayer,
              to_layer: toLayer,
              from_file: file,
              to_file: imp.resolved,
              line: imp.line,
              column: imp.column,
              severity: 'error',
              message: `Layer '${fromLayer}' is only allowed to depend on [${fromLayerDef.allowed_dependencies.join(', ')}], not '${toLayer}'`,
              source_snippet: imp.snippet,
            });
          }
        }

        // Configured rule definitions
        for (const rule of rules) {
          if (rule.from !== fromLayer) continue;
          if (rule.severity === 'off') continue;

          const isDeniedByList = Array.isArray(rule.deny) && rule.deny.includes(toLayer);
          const isNotAllowedByList =
            Array.isArray(rule.allow) && rule.allow.length > 0 && !rule.allow.includes(toLayer);
          const isDeniedByTo = rule.to === toLayer && (rule.mode ?? 'deny') === 'deny';
          const isNotAllowedByTo = rule.to !== undefined && rule.to !== toLayer && rule.mode === 'allow';

          if (isDeniedByList || isNotAllowedByList || isDeniedByTo || isNotAllowedByTo) {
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

    return violations;
  }

  /**
   * Detects circular dependency loops using Tarjan's SCC algorithm and distinct cycle enumeration.
   * Honors `cycles.enabled`, `cycles.severity`, `cycles.max_depth`, and `cycles.ignore_type_only`.
   */
  public detectCycles(): DetectedCycle[] {
    const cyclesCfg = this.config.cycles;
    if (cyclesCfg?.enabled === false) return [];
    if (cyclesCfg?.severity === 'off') return [];

    const severity: 'error' | 'warn' | 'info' =
      cyclesCfg?.severity === 'warn'
        ? 'warn'
        : cyclesCfg?.severity === 'info'
          ? 'info'
          : 'error';
    const maxDepth =
      typeof cyclesCfg?.max_depth === 'number' && cyclesCfg.max_depth > 0
        ? cyclesCfg.max_depth
        : Infinity;
    const ignoreTypeOnly = Boolean(cyclesCfg?.ignore_type_only);

    const files = this.getFiles().filter((f) => f !== 'archon.config.json');
    const adj = new Map<string, string[]>();
    const importMeta = new Map<string, { line: number; column: number; snippet: string }>();

    for (const f of files) {
      adj.set(f, []);
    }

    for (const file of files) {
      const imps = this.extractImports(file);
      const seenTargets = new Set<string>();
      for (const imp of imps) {
        if (ignoreTypeOnly && imp.isTypeOnly) continue;
        if (imp.resolved && adj.has(imp.resolved) && !seenTargets.has(imp.resolved)) {
          seenTargets.add(imp.resolved);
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
          sccs.push(scc.sort());
        }
      }
    };

    for (const file of files) {
      if (!indices.has(file)) {
        strongConnect(file);
      }
    }

    const detectedCycles: DetectedCycle[] = [];
    const seenCanonical = new Set<string>();
    const MAX_CYCLES_PER_SCC = 25;

    for (const scc of sccs) {
      const sccSet = new Set(scc);
      let foundInScc = 0;

      // Handle self-loop
      for (const node of scc) {
        if ((adj.get(node) || []).includes(node)) {
          if (1 <= maxDepth) {
            const canon = canonicalizeCycle([node]);
            if (!seenCanonical.has(canon)) {
              seenCanonical.add(canon);
              const meta = importMeta.get(`${node}->${node}`) || { line: 1, column: 1, snippet: '' };
              const suppressed = this.isLineSuppressed(node, meta.line - 1, 'cycles');
              if (!suppressed) {
                detectedCycles.push({
                  cycle: [node, node],
                  length: 1,
                  files: [node],
                  steps: [
                    {
                      from: node,
                      to: node,
                      from_file: node,
                      to_file: node,
                      line: meta.line,
                      column: meta.column,
                      kind: 'Import',
                    },
                  ],
                  break_point: {
                    from: node,
                    to: node,
                    reason: 'Remove self-referential import',
                  },
                  severity,
                  message: `Circular dependency detected: ${node} -> ${node}`,
                });
                foundInScc++;
              }
            }
          }
        }
      }

      if (scc.length < 2) continue;

      // Enumerate distinct elementary cycles within the SCC (bounded for performance)
      for (let startIdx = 0; startIdx < scc.length && foundInScc < MAX_CYCLES_PER_SCC; startIdx++) {
        const startNode = scc[startIdx];
        const allowed = new Set(scc.slice(startIdx));
        const path: string[] = [startNode];
        const inPath = new Set<string>([startNode]);

        const dfs = (curr: string) => {
          if (foundInScc >= MAX_CYCLES_PER_SCC) return;
          if (path.length > maxDepth) return;

          const neighbors = adj.get(curr) || [];
          for (const next of neighbors) {
            if (!sccSet.has(next) || !allowed.has(next)) continue;

            if (next === startNode && path.length >= 2) {
              const canon = canonicalizeCycle(path);
              if (!seenCanonical.has(canon)) {
                seenCanonical.add(canon);
                const fullCycle = [...path, startNode];
                const steps: CycleStep[] = [];
                for (let i = 0; i < path.length; i++) {
                  const from = fullCycle[i];
                  const to = fullCycle[i + 1];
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

                // Honor cycles / circular-dependency file/line suppression in any participating file
                const isSuppressed = steps.some(
                  (step) =>
                    this.isLineSuppressed(step.from_file, step.line - 1, 'cycles') ||
                    this.isLineSuppressed(step.from_file, step.line - 1, 'circular-dependency')
                );
                if (!isSuppressed) {
                  const lastStep = steps[steps.length - 1];
                  detectedCycles.push({
                    cycle: fullCycle,
                    length: steps.length,
                    files: Array.from(new Set(path)),
                    steps,
                    break_point: {
                      from: lastStep.from,
                      to: lastStep.to,
                      reason:
                        'Decouple cyclical dependency by introducing an interface or extracting shared types',
                    },
                    severity,
                    message: `Circular dependency detected: ${fullCycle.join(' -> ')}`,
                  });
                  foundInScc++;
                }
              }
            } else if (!inPath.has(next) && path.length < maxDepth) {
              inPath.add(next);
              path.push(next);
              dfs(next);
              path.pop();
              inPath.delete(next);
            }
          }
        };

        dfs(startNode);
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
    const affectedFiles = directConsumers.length + transitiveConsumers.length + 1;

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

    const violatingEdges = new Set<string>();
    for (const v of violations) {
      violatingEdges.add(`${v.from_file}->${v.to_file}`);
    }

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
              kind: imp.isTypeOnly ? 'TypeOnlyImport' : 'Import',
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
        ruleName: 'cycles',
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
