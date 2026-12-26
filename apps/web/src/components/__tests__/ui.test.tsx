import { describe, it, expect, vi } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import {
  TacticalButton,
  TelemetryBadge,
  HairlineCard,
  MonospaceTabs,
  CommandHeader,
  TerminalGutter,
} from '../ui';
import { Navbar } from '../Navbar';
import App from '../../App';

describe('Kinetic Obsidian UI Primitives', () => {
  describe('TacticalButton', () => {
    it('renders with primary Sentinel Ember variant and mechanical 6px radius', () => {
      render(<TacticalButton variant="primary">Execute Scan</TacticalButton>);
      const btn = screen.getByRole('button', { name: /execute scan/i });
      expect(btn).toBeInTheDocument();
      expect(btn.className).toContain('bg-[#FF6B35]');
      expect(btn.className).toContain('rounded-[6px]');
      expect(btn.className).toContain('shadow-tactile');
    });

    it('renders secondary slate and danger crimson variants correctly', () => {
      const { rerender } = render(
        <TacticalButton variant="secondary">Secondary Action</TacticalButton>
      );
      let btn = screen.getByRole('button', { name: /secondary action/i });
      expect(btn.className).toContain('bg-[#151821]');
      expect(btn.className).toContain('border-[#2D3445]');

      rerender(<TacticalButton variant="danger">Abort Operation</TacticalButton>);
      btn = screen.getByRole('button', { name: /abort operation/i });
      expect(btn.className).toContain('text-[#FF4D4D]');
    });

    it('handles click events and disabled state', () => {
      const handleClick = vi.fn();
      const { rerender } = render(
        <TacticalButton onClick={handleClick}>Click Me</TacticalButton>
      );
      const btn = screen.getByRole('button', { name: /click me/i });
      fireEvent.click(btn);
      expect(handleClick).toHaveBeenCalledTimes(1);

      rerender(
        <TacticalButton disabled onClick={handleClick}>
          Disabled
        </TacticalButton>
      );
      fireEvent.click(screen.getByRole('button', { name: /disabled/i }));
      expect(handleClick).toHaveBeenCalledTimes(1);
    });
  });

  describe('TelemetryBadge', () => {
    it('renders success status with Radar Emerald and tabular numbers', () => {
      render(
        <TelemetryBadge status="success" dot pulse label="0 VIOLATIONS" />
      );
      const badge = screen.getByText('0 VIOLATIONS');
      expect(badge).toBeInTheDocument();
      const container = badge.closest('[data-component="telemetry-badge"]');
      expect(container?.className).toContain('text-[#00E599]');
      expect(container?.className).toContain('tabular-nums');
      expect(container?.className).toContain('font-mono');
      expect(container?.className).toContain('rounded-[3px]');
    });

    it('renders error, warning, and info semantic tokens', () => {
      const { rerender } = render(
        <TelemetryBadge status="error" label="1 CYCLE DETECTED" />
      );
      let container = screen.getByText('1 CYCLE DETECTED').closest('[data-component="telemetry-badge"]');
      expect(container?.className).toContain('text-[#FF4D4D]');

      rerender(<TelemetryBadge status="warning" label="DEPRECATED" />);
      container = screen.getByText('DEPRECATED').closest('[data-component="telemetry-badge"]');
      expect(container?.className).toContain('text-[#FBBF24]');

      rerender(<TelemetryBadge status="info" label="REACHABILITY" />);
      container = screen.getByText('REACHABILITY').closest('[data-component="telemetry-badge"]');
      expect(container?.className).toContain('text-[#38BDF8]');
    });
  });

  describe('HairlineCard', () => {
    it('renders with obsidian surface #0E1015 and subtle hairline border #1E222D', () => {
      render(
        <HairlineCard data-testid="test-card">
          <span>Card Content</span>
        </HairlineCard>
      );
      const card = screen.getByTestId('test-card');
      expect(card).toBeInTheDocument();
      expect(card.className).toContain('bg-[#0E1015]');
      expect(card.className).toContain('border-[#1E222D]');
      expect(card.className).toContain('rounded-[8px]');
      expect(card.className).toContain('shadow-tactile');
    });

    it('supports interactive hover elevation styling', () => {
      render(
        <HairlineCard interactive data-testid="interactive-card">
          <span>Interactive</span>
        </HairlineCard>
      );
      const card = screen.getByTestId('interactive-card');
      expect(card.className).toContain('hover:bg-[#151821]');
      expect(card.className).toContain('hover:border-[#2D3445]');
      expect(card.className).toContain('cursor-pointer');
    });
  });

  describe('MonospaceTabs', () => {
    it('renders tab items with accessibility roles and active indicator', () => {
      const tabs = [
        { id: 'cli', label: 'CLI Output', count: 3 },
        { id: 'ir', label: 'Petgraph IR' },
      ];
      const onChange = vi.fn();

      render(
        <MonospaceTabs tabs={tabs} activeTab="cli" onChange={onChange} />
      );

      const tablist = screen.getByRole('tablist');
      expect(tablist).toBeInTheDocument();

      const cliTab = screen.getByRole('tab', { name: /cli output/i });
      expect(cliTab).toHaveAttribute('aria-selected', 'true');

      const irTab = screen.getByRole('tab', { name: /petgraph ir/i });
      expect(irTab).toHaveAttribute('aria-selected', 'false');

      fireEvent.click(irTab);
      expect(onChange).toHaveBeenCalledWith('ir');
    });

    it('supports keyboard navigation via ArrowRight and ArrowLeft', () => {
      const tabs = [
        { id: 'tab1', label: 'First' },
        { id: 'tab2', label: 'Second' },
      ];
      const onChange = vi.fn();

      render(
        <MonospaceTabs tabs={tabs} activeTab="tab1" onChange={onChange} />
      );

      const firstTab = screen.getByRole('tab', { name: /first/i });
      fireEvent.keyDown(firstTab, { key: 'ArrowRight' });
      expect(onChange).toHaveBeenCalledWith('tab2');
    });
  });

  describe('CommandHeader', () => {
    it('renders uppercase eyebrow, Space Grotesk title, and telemetry badge', () => {
      render(
        <CommandHeader
          eyebrow="SENTINEL INSPECTION"
          title="Layer Boundary Governance"
          description="Monorepo rules evaluator"
          telemetry={<TelemetryBadge status="success" label="ACTIVE" />}
        />
      );

      expect(screen.getByText('SENTINEL INSPECTION')).toBeInTheDocument();
      expect(screen.getByText('Layer Boundary Governance')).toBeInTheDocument();
      expect(screen.getByText('Monorepo rules evaluator')).toBeInTheDocument();
      expect(screen.getByText('ACTIVE')).toBeInTheDocument();
    });
  });

  describe('TerminalGutter', () => {
    it('renders terminal pane with traffic lights, title, and line numbers', () => {
      const sampleCode = `archon check\nscanning files...\n0 violations`;
      render(
        <TerminalGutter
          title="archon test terminal"
          language="bash"
          code={sampleCode}
          showLineNumbers={true}
        />
      );

      expect(screen.getByText('archon test terminal')).toBeInTheDocument();
      expect(screen.getByText('BASH')).toBeInTheDocument();
      expect(screen.getByText('1')).toBeInTheDocument();
      expect(screen.getByText('2')).toBeInTheDocument();
      expect(screen.getByText('3')).toBeInTheDocument();
      expect(screen.getByText('archon check')).toBeInTheDocument();
      expect(screen.getByText('COPY')).toBeInTheDocument();
    });
  });

  describe('Navbar Component', () => {
    it('renders Archon sentinel logo and navigates between views', () => {
      const handleSelectView = vi.fn();
      render(
        <Navbar
          activeView="landing"
          onSelectView={handleSelectView}
        />
      );

      expect(screen.getByText('ARCHON')).toBeInTheDocument();
      expect(screen.getByText('v1.0.0 SENTINEL')).toBeInTheDocument();
      expect(screen.getByText('AST SENTINEL ONLINE')).toBeInTheDocument();
      expect(screen.getByText('⌘K')).toBeInTheDocument();

      const nav = screen.getByRole('navigation', { name: 'Primary navigation' });
      expect(nav).toBeInTheDocument();

      const playgroundButton = screen.getByRole('button', { name: /^playground$/i });
      fireEvent.click(playgroundButton);
      expect(handleSelectView).toHaveBeenCalledWith('playground');
    });
  });

  describe('App Shell Integration', () => {
    it('renders the complete Kinetic Obsidian web application shell', () => {
      render(<App />);
      expect(screen.getByText('ARCHON')).toBeInTheDocument();
      expect(screen.getByText(/Architectural Guardrails at the Speed of Rust/i)).toBeInTheDocument();
      expect(screen.getAllByText('Launch Web Playground').length).toBeGreaterThan(0);
      expect(screen.getAllByText('Architecture Docs').length).toBeGreaterThan(0);
      expect(screen.getByText('ARCHON AST SENTINEL • MIT OR Apache-2.0 Dual License')).toBeInTheDocument();
    });

    it('switches views to playground and documentation hub and updates URL', () => {
      render(<App />);

      const playgroundNav = screen.getByRole('button', { name: 'Playground' });
      fireEvent.click(playgroundNav);
      expect(screen.getByText('Interactive Architectural Playground')).toBeInTheDocument();
      expect(window.location.pathname).toBe('/playground');
      expect(screen.getAllByText('domain/user.ts').length).toBeGreaterThan(0);

      const docsNav = screen.getAllByRole('button', { name: 'Architecture Docs' })[0];
      fireEvent.click(docsNav);
      expect(screen.getByText('Architecture Documentation Hub')).toBeInTheDocument();
      expect(window.location.pathname).toMatch(/^\/docs/);
      expect(screen.getByText('Clean Architecture Preset')).toBeInTheDocument();
    });

    it('opens only one modal when pressing Cmd+K on Docs view', () => {
      window.history.pushState(null, '', '/docs/getting-started');
      render(<App />);

      fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
      const dialogs = screen.getAllByRole('dialog');
      expect(dialogs).toHaveLength(1);
      expect(dialogs[0]).toHaveAttribute('aria-label', 'Documentation Search Modal');
    });
  });
});
