import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, act } from '@testing-library/react';
import { Playground } from '../../pages/Playground';
import { ArchonEngine } from '../../services/archonEngine';
import { getPreset } from '../../data/presets';

describe('Interactive WASM Playground (v0.8.3)', () => {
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

      const violations = engine.evaluateRules();
      expect(violations).toHaveLength(0);

      const cycles = engine.detectCycles();
      expect(cycles).toHaveLength(0);

      const graph = engine.exportGraphJson();
      expect(graph.nodes.length).toBeGreaterThanOrEqual(4);
      expect(graph.edges.length).toBeGreaterThanOrEqual(3);
    });

    it('detects illegal boundary breach when domain imports infrastructure', () => {
      const engine = new ArchonEngine();
      const preset = getPreset('cleanArchitecture');
      engine.loadConfig(preset.files['archon.config.json']);
      for (const [path, content] of Object.entries(preset.files)) {
        engine.setFile(path, content);
      }

      // Inject illegal import into domain/user.ts
      engine.setFile(
        'domain/user.ts',
        `import { PostgresUserRepository } from '../infrastructure/db';\nexport interface User { id: string; }`
      );

      const violations = engine.evaluateRules();
      expect(violations.length).toBeGreaterThan(0);
      expect(violations[0].from_layer).toBe('domain');
      expect(violations[0].to_layer).toBe('infrastructure');
      expect(violations[0].from_file).toBe('domain/user.ts');
    });

    it('suppresses violations via inline pragma // archon-ignore-line', () => {
      const engine = new ArchonEngine();
      const preset = getPreset('cleanArchitecture');
      engine.loadConfig(preset.files['archon.config.json']);
      for (const [path, content] of Object.entries(preset.files)) {
        engine.setFile(path, content);
      }

      // Inject illegal import with suppression pragma
      engine.setFile(
        'domain/user.ts',
        `// archon-ignore-line [domain-isolation]: intentional test exemption\nimport { PostgresUserRepository } from '../infrastructure/db';\nexport interface User { id: string; }`
      );

      const violations = engine.evaluateRules();
      expect(violations).toHaveLength(0);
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

      // Target domain/user.ts: userService and PostgresUserRepository both import it
      const impact = engine.computeImpact('domain/user.ts');
      expect(impact.target).toBe('domain/user.ts');
      expect(impact.direct_consumers.length).toBeGreaterThanOrEqual(2);
      expect(impact.statistics.direct_consumers_count).toBeGreaterThanOrEqual(2);
      expect(impact.statistics.affected_percentage).toBeGreaterThan(0);
    });
  });

  describe('Component & Page Integration Tests', () => {
    it('renders the playground with command header and default Clean Architecture preset', () => {
      render(<Playground />);

      expect(screen.getByText('Interactive Architectural Playground')).toBeInTheDocument();
      expect(screen.getByText('Clean Architecture')).toBeInTheDocument();
      expect(screen.getByText('Hexagonal (Ports & Adapters)')).toBeInTheDocument();
      expect(screen.getByText('Circular Import Trap')).toBeInTheDocument();

      // Editor should show initial clean architecture files
      expect(screen.getAllByText('domain/user.ts').length).toBeGreaterThan(0);
      expect(screen.getAllByText('application/userService.ts').length).toBeGreaterThan(0);
      expect(screen.getAllByText('infrastructure/db.ts').length).toBeGreaterThan(0);

      // Initially clean
      expect(screen.getByText(/0 VIOLATIONS/i)).toBeInTheDocument();
    });

    it('switches presets instantly when clicking preset selector tabs', () => {
      render(<Playground />);

      // Switch to Hexagonal preset
      const hexButton = screen.getByRole('button', { name: /Hexagonal/i });
      fireEvent.click(hexButton);

      expect(screen.getAllByText('core/domain/order.ts').length).toBeGreaterThan(0);
      expect(screen.getAllByText('ports/orderRepository.ts').length).toBeGreaterThan(0);
      expect(screen.getAllByText('adapters/inbound/orderController.ts').length).toBeGreaterThan(0);

      // Switch to Circular Import Trap preset
      const cycleButton = screen.getByRole('button', { name: /Circular Import Trap/i });
      fireEvent.click(cycleButton);

      expect(screen.getAllByText('modules/auth.ts').length).toBeGreaterThan(0);
      expect(screen.getAllByText('modules/session.ts').length).toBeGreaterThan(0);
      expect(screen.getAllByText('modules/token.ts').length).toBeGreaterThan(0);

      // Circular dependency diagnostic is triggered
      expect(screen.getAllByText(/CYCLE LOOP/i).length).toBeGreaterThan(0);
    });

    it('evaluates rules dynamically on code edit introducing an illegal import', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      // Verify initially clean
      expect(screen.getByText(/CLEAN • 0 VIOLATIONS/i)).toBeInTheDocument();

      // Find code textarea
      const textarea = screen.getByRole('textbox', { name: /Code editor for/i });

      // Add forbidden import to domain/user.ts: importing infrastructure directly
      fireEvent.change(textarea, {
        target: {
          value: `import { PostgresUserRepository } from '../infrastructure/db';\nexport interface User { id: string; }`,
        },
      });

      // Advance timers past the 100ms debounce
      act(() => {
        vi.advanceTimersByTime(150);
      });

      // A violation should be displayed
      expect(screen.getAllByText('1 VIOLATION').length).toBeGreaterThan(0);
      expect(screen.getByText('domain-isolation')).toBeInTheDocument();
      expect(screen.getAllByText(/Domain layer must not depend on application, infrastructure, or UI layers/i).length).toBeGreaterThan(0);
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

      // The graph canvas renders a "VIOLATION" label on the edge midpoint
      expect(screen.getByText('VIOLATION')).toBeInTheDocument();
    });

    it('calculates and displays blast-radius impact on node click', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      // Find the node for domain/user.ts
      const domainNodes = screen.getAllByText('domain/user.ts');
      const graphNodeText = domainNodes[domainNodes.length - 1]; // inside SVG

      fireEvent.click(graphNodeText);

      // Downstream blast radius HUD should appear
      expect(screen.getByText('DOWNSTREAM BLAST RADIUS')).toBeInTheDocument();
      expect(screen.getByText(/Direct:/i)).toBeInTheDocument();
      expect(screen.getByText(/CLEAR RADAR/i)).toBeInTheDocument();

      // Clear radar
      const clearBtn = screen.getByRole('button', { name: /CLEAR RADAR/i });
      fireEvent.click(clearBtn);
      expect(screen.queryByText('DOWNSTREAM BLAST RADIUS')).not.toBeInTheDocument();
    });

    it('navigates directly to file and highlights line when clicking a diagnostic item', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      // Switch to userService.ts
      const userTab = screen.getByText('application/userService.ts');
      fireEvent.click(userTab);

      // Introduce violation in userService.ts (importing ui)
      const textarea = screen.getByRole('textbox', { name: /Code editor for/i });
      fireEvent.change(textarea, {
        target: {
          value: `import { UserCard } from '../ui/UserCard';\nexport class UserService {}`,
        },
      });

      act(() => {
        vi.advanceTimersByTime(150);
      });

      expect(screen.getAllByText('1 VIOLATION').length).toBeGreaterThan(0);

      // Switch back to domain/user.ts tab so activeFile is different
      const domainTab = screen.getAllByText('domain/user.ts')[0];
      fireEvent.click(domainTab);

      // Click the diagnostic coordinate button: application/userService.ts:1:1
      const navBtn = screen.getByText(/application\/userService\.ts:1/i);
      fireEvent.click(navBtn);

      // Editor should have navigated back to application/userService.ts
      const editorLabel = screen.getByRole('textbox', { name: /Code editor for application\/userService\.ts/i });
      expect(editorLabel).toBeInTheDocument();
    });

    it('supports 1-Click Facade Fix to immediately decouple forbidden import', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      // Switch to userService.ts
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

      expect(screen.getAllByText('1 VIOLATION').length).toBeGreaterThan(0);
      expect(screen.getByText('application-isolation')).toBeInTheDocument();

      // Click "1-Click Facade Fix" button
      const fixBtn = screen.getByRole('button', { name: /1-Click Facade Fix/i });
      fireEvent.click(fixBtn);

      act(() => {
        vi.advanceTimersByTime(150);
      });

      // Violation should be resolved
      expect(screen.getByText(/CLEAN • 0 VIOLATIONS/i)).toBeInTheDocument();
    });

    it('supports Add Ignore Pragma to suppress violation', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      // Switch to userService.ts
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

      expect(screen.getAllByText('1 VIOLATION').length).toBeGreaterThan(0);
      expect(screen.getByText('application-isolation')).toBeInTheDocument();

      // Click "Add Ignore Pragma"
      const ignoreBtn = screen.getByRole('button', { name: /Add Ignore Pragma/i });
      fireEvent.click(ignoreBtn);

      act(() => {
        vi.advanceTimersByTime(150);
      });

      // Violation should be suppressed
      expect(screen.getByText(/CLEAN • 0 VIOLATIONS/i)).toBeInTheDocument();
    });

    it('adds and removes files in the editor', () => {
      render(<Playground initialPresetId="cleanArchitecture" />);

      // Click add file (+)
      const addBtn = screen.getByRole('button', { name: /Add new file/i });
      fireEvent.click(addBtn);

      // Enter filename
      const input = screen.getByPlaceholderText('domain/order.ts');
      fireEvent.change(input, { target: { value: 'domain/order.ts' } });
      fireEvent.keyDown(input, { key: 'Enter' });

      // Tab should appear
      expect(screen.getAllByText('domain/order.ts').length).toBeGreaterThan(0);

      // Close the tab
      const closeBtn = screen.getByRole('button', { name: /Close domain\/order\.ts/i });
      fireEvent.click(closeBtn);

      // Tab should be removed
      expect(screen.queryByText('domain/order.ts')).not.toBeInTheDocument();
    });
  });
});
