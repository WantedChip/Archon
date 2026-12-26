import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, act } from '@testing-library/react';
import { Playground } from '../../pages/Playground';
import { ArchonEngine, matchPattern } from '../../services/archonEngine';
import { getPreset } from '../../data/presets';

describe('Interactive Architectural Playground (Client-Side Simulation)', () => {
  beforeEach(() => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
  });

  describe('ArchonEngine Unit Tests', () => {
    it('initializes clean architecture and detects 0 violations', () => {
      const engine = new ArchonEngine();
      const preset = getPreset('cleanArchitecture');
      engine.loadConfig(preset.files['archon.config.json']);
      for (const [path, content] of Object.entries(preset.files)) {
        engine.setFile(path, content);
      }

      expect(engine.evaluateRules()).toHaveLength(0);
      expect(engine.detectCycles()).toHaveLength(0);

      const graph = engine.exportGraphJson();
      expect(graph.nodes.length).toBeGreaterThanOrEqual(4);
      expect(graph.edges.length).toBeGreaterThanOrEqual(3);
    });

    it('matches glob patterns strictly without substring bugs or unescaped dots', () => {
      expect(matchPattern('foo.ts', 'fooXts')).toBe(false);
      expect(matchPattern('foo.ts', 'foo.ts')).toBe(true);
      expect(matchPattern('**/domain/**', 'domain/user.ts')).toBe(true);
      expect(matchPattern('**/domain/**', 'src/domain/user.ts')).toBe(true);
      expect(matchPattern('**/domain/**', 'mydomain/user.ts')).toBe(false);
      expect(matchPattern('domain/**', 'src/domain/user.ts')).toBe(false);
    });

    it('detects illegal boundary breach including multi-line and re-export imports', () => {
      const engine = new ArchonEngine();
      const preset = getPreset('cleanArchitecture');
      engine.loadConfig(preset.files['archon.config.json']);
      for (const [path, content] of Object.entries(preset.files)) {
        engine.setFile(path, content);
      }

      engine.setFile(
        'domain/user.ts',
        `import {\n  PostgresUserRepository,\n} from '../infrastructure/db';\nexport { UserCard } from '../ui/UserCard';\nexport interface User { id: string; }`
      );

      const violations = engine.evaluateRules();
      expect(violations.length).toBe(2);
      expect(violations[0].to_layer).toBe('infrastructure');
      expect(violations[0].line).toBe(3);
      expect(violations[1].to_layer).toBe('ui');
      expect(violations[1].line).toBe(4);
    });

    it('suppresses violations strictly via archon-ignore-next-line and scoped archon-ignore-file', () => {
      const engine = new ArchonEngine();
      const preset = getPreset('cleanArchitecture');
      engine.loadConfig(preset.files['archon.config.json']);
      for (const [path, content] of Object.entries(preset.files)) {
        engine.setFile(path, content);
      }

      // Matching rule on archon-ignore-next-line suppresses
      engine.setFile(
        'domain/user.ts',
        `// archon-ignore-next-line domain-isolation: intentional test exemption\nimport { PostgresUserRepository } from '../infrastructure/db';\nexport interface User { id: string; }`
      );
      expect(engine.evaluateRules()).toHaveLength(0);

      // Non-matching rule on archon-ignore-file does NOT suppress domain-isolation
      engine.setFile(
        'domain/user.ts',
        `// archon-ignore-file unrelated-rule\nimport { PostgresUserRepository } from '../infrastructure/db';\nexport interface User { id: string; }`
      );
      expect(engine.evaluateRules()).toHaveLength(1);
    });

    it('honors cycles.enabled, cycles.severity, cycles.max_depth, and cycles.ignore_type_only', () => {
      const engine = new ArchonEngine();
      const preset = getPreset('cycleTrap');
      engine.loadConfig(
        JSON.stringify({
          version: '1',
          layers: [{ name: 'modules', patterns: ['**/modules/**', 'modules/**'] }],
          rules: [],
          cycles: { enabled: false, severity: 'error' },
        })
      );
      for (const [path, content] of Object.entries(preset.files)) {
        if (path !== 'archon.config.json') engine.setFile(path, content);
      }
      expect(engine.detectCycles()).toHaveLength(0);

      // Max depth 2 skips 3-node cycle
      engine.loadConfig(
        JSON.stringify({
          version: '1',
          layers: [{ name: 'modules', patterns: ['**/modules/**', 'modules/**'] }],
          rules: [],
          cycles: { enabled: true, severity: 'warn', max_depth: 2 },
        })
      );
      expect(engine.detectCycles()).toHaveLength(0);

      // Type-only import cycle ignored when ignore_type_only is true
      engine.setFile('modules/token.ts', `import type { getSystemMasterKey } from './auth';`);
      engine.loadConfig(
        JSON.stringify({
          version: '1',
          layers: [{ name: 'modules', patterns: ['**/modules/**', 'modules/**'] }],
          rules: [],
          cycles: { enabled: true, severity: 'warn', max_depth: 10, ignore_type_only: true },
        })
      );
      expect(engine.detectCycles()).toHaveLength(0);
    });

    it('detects 3-node cycle in cycleTrap preset using Tarjan SCC algorithm', () => {
      const engine = new ArchonEngine();
      const preset = getPreset('cycleTrap');
      engine.loadConfig(preset.files['archon.config.json']);
      for (const [path, content] of Object.entries(preset.files)) {
        engine.setFile(path, content);
      }

      const cycles = engine.detectCycles();
      expect(cycles.length).toBe(1);
      expect(cycles[0].length).toBe(3);
      expect(cycles[0].files).toContain('modules/auth.ts');
      expect(cycles[0].files).toContain('modules/session.ts');
      expect(cycles[0].files).toContain('modules/token.ts');
      expect(cycles[0].break_point).toBeDefined();
    });

    it('computes downstream blast-radius reachability for a core domain node', () => {
      const engine = new ArchonEngine();
      const preset = getPreset('cleanArchitecture');
      engine.loadConfig(preset.files['archon.config.json']);
      for (const [path, content] of Object.entries(preset.files)) {
        engine.setFile(path, content);
      }

      const impact = engine.computeImpact('domain/user.ts');
      expect(impact.target).toBe('domain/user.ts');
      expect(impact.direct_consumers.length).toBeGreaterThanOrEqual(2);
      expect(impact.statistics.direct_consumers_count).toBeGreaterThanOrEqual(2);
      expect(impact.statistics.affected_percentage).toBeGreaterThan(0);
    });
  });

  describe('Component & Page Integration Tests', () => {
    it('renders the playground honestly as client-side simulation with default preset', () => {
      render(<Playground />);

      expect(screen.getByText('Interactive Architectural Playground')).toBeInTheDocument();
      expect(screen.getByText('ENGINE READY')).toBeInTheDocument();
      expect(
        screen.getAllByText(/CLIENT-SIDE TYPESCRIPT SIMULATION/i).length
      ).toBeGreaterThan(0);
      expect(screen.getAllByText('domain/user.ts').length).toBeGreaterThan(0);
      expect(screen.getByText(/0 VIOLATIONS/i)).toBeInTheDocument();
    });

    it('switches presets instantly when clicking preset selector tabs', () => {
      render(<Playground />);

      fireEvent.click(screen.getByRole('button', { name: /Hexagonal/i }));
      expect(screen.getAllByText('core/domain/order.ts').length).toBeGreaterThan(0);

      fireEvent.click(screen.getByRole('button', { name: /Circular Import Trap/i }));
      expect(screen.getAllByText('modules/auth.ts').length).toBeGreaterThan(0);
      expect(screen.getAllByText(/CYCLE LOOP/i).length).toBeGreaterThan(0);
    });

    it('evaluates rules dynamically on code edit introducing an illegal import', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      expect(screen.getByText(/CLEAN • 0 VIOLATIONS/i)).toBeInTheDocument();

      const textarea = screen.getByRole('textbox', { name: /Code editor for/i });
      fireEvent.change(textarea, {
        target: {
          value: `import { PostgresUserRepository } from '../infrastructure/db';\nexport interface User { id: string; }`,
        },
      });

      act(() => {
        vi.advanceTimersByTime(150);
      });

      // Detects both boundary violation (domain-isolation) and real 2-node cycle (domain <-> infrastructure)
      expect(screen.getAllByText(/2 VIOLATIONS/i).length).toBeGreaterThan(0);
      expect(screen.getByText('domain-isolation')).toBeInTheDocument();
      expect(screen.getByText('cycles')).toBeInTheDocument();
    });

    it('highlights violating edges on the dependency graph canvas', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      const textarea = screen.getByRole('textbox', { name: /Code editor for/i });
      fireEvent.change(textarea, {
        target: {
          value: `import { PostgresUserRepository } from '../infrastructure/db';\nexport interface User { id: string; }`,
        },
      });

      act(() => {
        vi.advanceTimersByTime(150);
      });

      expect(screen.getByText('VIOLATION')).toBeInTheDocument();
    });

    it('calculates and displays blast-radius impact on keyboard or click selection', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      const domainNodeBtn = screen.getByRole('button', {
        name: /Select domain\/user\.ts/i,
      });
      fireEvent.keyDown(domainNodeBtn, { key: 'Enter' });

      expect(screen.getByText('DOWNSTREAM BLAST RADIUS')).toBeInTheDocument();
      expect(screen.getByText(/Direct:/i)).toBeInTheDocument();

      fireEvent.click(screen.getByRole('button', { name: /CLEAR RADAR/i }));
      expect(screen.queryByText('DOWNSTREAM BLAST RADIUS')).not.toBeInTheDocument();
    });

    it('navigates directly to file and highlights line when clicking a diagnostic item', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      fireEvent.click(screen.getByText('application/userService.ts'));

      const textarea = screen.getByRole('textbox', { name: /Code editor for/i });
      fireEvent.change(textarea, {
        target: {
          value: `import { UserCard } from '../ui/UserCard';\nexport class UserService {}`,
        },
      });

      act(() => {
        vi.advanceTimersByTime(150);
      });

      fireEvent.click(screen.getAllByText('domain/user.ts')[0]);
      fireEvent.click(screen.getAllByText(/application\/userService\.ts:1/i)[0]);

      expect(
        screen.getByRole('textbox', { name: /Code editor for application\/userService\.ts/i })
      ).toBeInTheDocument();
    });

    it('supports Comment Out Import (Demo) action to resolve forbidden import', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      fireEvent.click(screen.getByText('application/userService.ts'));
      fireEvent.change(screen.getByRole('textbox', { name: /Code editor for/i }), {
        target: {
          value: `import { PostgresUserRepository } from '../infrastructure/db';\nexport class UserService {}`,
        },
      });

      act(() => {
        vi.advanceTimersByTime(150);
      });

      expect(screen.getByText('application-isolation')).toBeInTheDocument();
      fireEvent.click(screen.getByRole('button', { name: /Comment Out Import \(Demo\)/i }));

      act(() => {
        vi.advanceTimersByTime(150);
      });

      expect(screen.getByText(/CLEAN • 0 VIOLATIONS/i)).toBeInTheDocument();
    });

    it('supports Add Ignore Pragma inserting archon-ignore-next-line', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      fireEvent.click(screen.getByText('application/userService.ts'));
      const textarea = screen.getByRole('textbox', { name: /Code editor for/i });
      fireEvent.change(textarea, {
        target: {
          value: `import { PostgresUserRepository } from '../infrastructure/db';\nexport class UserService {}`,
        },
      });

      act(() => {
        vi.advanceTimersByTime(150);
      });

      fireEvent.click(screen.getByRole('button', { name: /Add Ignore Pragma/i }));

      act(() => {
        vi.advanceTimersByTime(150);
      });

      expect(screen.getByText(/CLEAN • 0 VIOLATIONS/i)).toBeInTheDocument();
      expect((textarea as HTMLTextAreaElement).value).toContain(
        '// archon-ignore-next-line application-isolation:'
      );
    });

    it('adds and deletes files in the editor with accurate Delete label', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      fireEvent.click(screen.getByRole('button', { name: /Add new file/i }));
      const input = screen.getByPlaceholderText('domain/order.ts');
      fireEvent.change(input, { target: { value: 'domain/order.ts' } });
      fireEvent.keyDown(input, { key: 'Enter' });

      expect(screen.getAllByText('domain/order.ts').length).toBeGreaterThan(0);

      fireEvent.click(screen.getByRole('button', { name: /Delete domain\/order\.ts/i }));
      expect(screen.queryByText('domain/order.ts')).not.toBeInTheDocument();
    });
  });
});
