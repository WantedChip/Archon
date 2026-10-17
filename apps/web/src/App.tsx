import React, { useState, useEffect } from 'react';
import {
  Shield,
  Terminal,
  Zap,
  GitBranch,
  AlertTriangle,
  Code2,
  FileCode,
} from 'lucide-react';
import { Navbar, NavView } from './components/Navbar';
import {
  TacticalButton,
  TelemetryBadge,
  HairlineCard,
  CommandHeader,
  TerminalGutter,
} from './components/ui';
import { Landing } from './pages/Landing';

export const App: React.FC = () => {
  const [activeView, setActiveView] = useState<NavView>('landing');
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);

  // Global keyboard shortcut listener for ⌘K / Ctrl+K
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setCommandPaletteOpen((prev) => !prev);
      }
      if (e.key === 'Escape') {
        setCommandPaletteOpen(false);
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, []);

  return (
    <div className="min-h-screen flex flex-col bg-[#08090C] text-[#F1F5F9]">
      <Navbar
        activeView={activeView}
        onSelectView={setActiveView}
        onOpenCommandPalette={() => setCommandPaletteOpen(true)}
      />

      <main className="flex-1 max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-8 w-full">
        {/* VIEW 1: LANDING OVERVIEW */}
        {activeView === 'landing' && (
          <Landing
            onLaunchPlayground={() => setActiveView('playground')}
            onOpenDocs={() => setActiveView('docs')}
          />
        )}

        {/* VIEW 2: WASM PLAYGROUND PREVIEW (v0.8.3 Foundations) */}
        {activeView === 'playground' && (
          <div className="space-y-6">
            <CommandHeader
              eyebrow="IN-BROWSER WASM ENVIRONMENT"
              title="Interactive Architectural Playground"
              description="Test polyglot boundary evaluation and cycle detection directly in your browser powered by archon-wasm."
              telemetry={<TelemetryBadge status="success" size="xs" dot label="WASM ENGINE READY" />}
              actions={
                <div className="flex items-center gap-2">
                  <TacticalButton variant="secondary" size="sm">
                    Reset Workspace
                  </TacticalButton>
                  <TacticalButton variant="primary" size="sm" icon={<Zap className="w-3.5 h-3.5" />}>
                    Evaluate AST Graph
                  </TacticalButton>
                </div>
              }
            />

            <div className="grid grid-cols-1 lg:grid-cols-12 gap-6">
              {/* Virtual Code Editor Frame */}
              <div className="lg:col-span-7 space-y-3">
                <div className="flex items-center justify-between bg-[#0E1015] border border-[#1E222D] px-3 py-2 rounded-[6px]">
                  <div className="flex items-center gap-2 font-mono text-xs">
                    <FileCode className="w-4 h-4 text-[#FF6B35]" />
                    <span className="font-medium text-[#F1F5F9]">domain/order_service.ts</span>
                    <TelemetryBadge status="warning" size="xs" label="DIRTY" />
                  </div>
                  <div className="flex items-center gap-2 font-mono text-xs text-[#64748B]">
                    <span>TypeScript 5.7</span>
                    <span>•</span>
                    <span>UTF-8</span>
                  </div>
                </div>

                <TerminalGutter
                  title="Virtual Editor: domain/order_service.ts"
                  language="typescript"
                  code={`// Simulated Clean Architecture Layer Workspace
import { Order, OrderId } from './entities/order';
import { CustomerId } from './entities/customer';
// ✖ Illegal boundary import: domain importing infrastructure directly
import { PostgresOrderRepository } from '../infrastructure/postgres_repo';

export class OrderService {
  constructor(private repo: PostgresOrderRepository) {}

  async completeOrder(id: OrderId): Promise<Order> {
    const order = await this.repo.findById(id);
    order.markCompleted();
    return this.repo.save(order);
  }
}`}
                  maxHeight="380px"
                />
              </div>

              {/* Real-time Diagnostics & Rule Matrix */}
              <div className="lg:col-span-5 space-y-4">
                <HairlineCard padding="sm">
                  <div className="space-y-3">
                    <div className="flex items-center justify-between border-b border-[#1E222D] pb-2">
                      <span className="font-mono text-xs font-semibold text-[#F1F5F9]">
                        ACTIVE DIAGNOSTICS
                      </span>
                      <TelemetryBadge status="error" size="xs" label="1 VIOLATION" />
                    </div>

                    <div className="p-2.5 rounded-[4px] bg-[#FF4D4D]/10 border border-[#FF4D4D]/30 space-y-1.5 font-mono text-xs">
                      <div className="flex items-center justify-between text-[#FF4D4D] font-medium">
                        <span className="flex items-center gap-1.5">
                          <AlertTriangle className="w-3.5 h-3.5" />
                          <span>layer-boundary-breach</span>
                        </span>
                        <span>Line 5:1</span>
                      </div>
                      <p className="text-[#F1F5F9] text-[11px] leading-relaxed">
                        Layer <code>domain</code> is forbidden from importing layer{' '}
                        <code>infrastructure</code>.
                      </p>
                      <div className="pt-1 flex items-center gap-2">
                        <TacticalButton variant="danger" size="sm">
                          1-Click Facade Fix
                        </TacticalButton>
                        <TacticalButton variant="ghost" size="sm">
                          Add Ignore Pragma
                        </TacticalButton>
                      </div>
                    </div>

                    <div className="pt-2 border-t border-[#1E222D] space-y-2">
                      <span className="font-mono text-[11px] text-[#64748B] uppercase tracking-wider">
                        EVALUATION TELEMETRY
                      </span>
                      <div className="grid grid-cols-2 gap-2 font-mono text-xs">
                        <div className="p-2 bg-[#060709] rounded border border-[#1E222D]">
                          <span className="text-[#64748B]">WASM Time:</span>{' '}
                          <span className="text-[#00E599] font-bold">1.84ms</span>
                        </div>
                        <div className="p-2 bg-[#060709] rounded border border-[#1E222D]">
                          <span className="text-[#64748B]">Cycles:</span>{' '}
                          <span className="text-[#00E599] font-bold">0 detected</span>
                        </div>
                      </div>
                    </div>
                  </div>
                </HairlineCard>
              </div>
            </div>
          </div>
        )}

        {/* VIEW 3: ARCHITECTURE DOCS PREVIEW (v0.8.4 Foundations) */}
        {activeView === 'docs' && (
          <div className="space-y-8">
            <CommandHeader
              eyebrow="SPECIFICATION & RULES"
              title="Architecture Documentation Hub"
              description="Declarative rule schemas, layer definitions, cycle prevention, and CI/CD workflow presets."
            />

            <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
              <HairlineCard padding="md">
                <div className="space-y-4">
                  <div className="flex items-center gap-2">
                    <Code2 className="w-5 h-5 text-[#FF6B35]" />
                    <h3 className="font-display text-lg font-bold text-[#F1F5F9]">
                      Clean Architecture Preset
                    </h3>
                  </div>
                  <p className="font-sans text-sm text-[#94A3B8]">
                    Standard Clean Architecture configuration with domain, application,
                    infrastructure, and presentation layers.
                  </p>
                  <TerminalGutter
                    title="archon.config.json"
                    language="json"
                    code={`{
  "$schema": "https://archon.dev/schema.v1.json",
  "layers": [
    { "name": "domain", "match": "**/domain/**" },
    { "name": "application", "match": "**/application/**" },
    { "name": "infrastructure", "match": "**/infrastructure/**" },
    { "name": "presentation", "match": "**/presentation/**" }
  ],
  "rules": [
    { "from": "domain", "deny": ["application", "infrastructure", "presentation"] },
    { "from": "application", "deny": ["infrastructure", "presentation"] },
    { "from": "infrastructure", "deny": ["presentation"] }
  ]
}`}
                    maxHeight="260px"
                  />
                </div>
              </HairlineCard>

              <HairlineCard padding="md">
                <div className="space-y-4">
                  <div className="flex items-center gap-2">
                    <GitBranch className="w-5 h-5 text-[#00E599]" />
                    <h3 className="font-display text-lg font-bold text-[#F1F5F9]">
                      GitHub Action PR Workflow
                    </h3>
                  </div>
                  <p className="font-sans text-sm text-[#94A3B8]">
                    Automated pull request diff evaluation and sticky comment reporting with
                    workflow annotations.
                  </p>
                  <TerminalGutter
                    title=".github/workflows/archon.yml"
                    language="yaml"
                    code={`name: Archon Architecture Guard
on: [push, pull_request]

jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: WantedChip/archon@v1
        with:
          config_path: "archon.config.json"
          strict: true
          annotations: true
          pr_comment: true`}
                    maxHeight="260px"
                  />
                </div>
              </HairlineCard>
            </div>
          </div>
        )}
      </main>

      {/* TACTICAL COMMAND PALETTE MODAL (⌘K) */}
      {commandPaletteOpen && (
        <div
          role="dialog"
          aria-modal="true"
          className="fixed inset-0 z-50 bg-[#08090C]/80 backdrop-blur-sm flex items-start justify-center pt-20 px-4"
          onClick={() => setCommandPaletteOpen(false)}
        >
          <div
            className="w-full max-w-lg bg-[#0E1015] border border-[#2D3445] rounded-[8px] shadow-tactile overflow-hidden font-mono text-xs"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center px-3 py-2.5 border-b border-[#1E222D] bg-[#060709]">
              <Terminal className="w-4 h-4 text-[#FF6B35] mr-2" />
              <input
                type="text"
                autoFocus
                placeholder="Type a command or jump to view (landing, playground, docs)..."
                className="w-full bg-transparent text-[#F1F5F9] placeholder-[#64748B] focus:outline-none text-xs"
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    const target = (e.target as HTMLInputElement).value.toLowerCase();
                    if (target.includes('play')) setActiveView('playground');
                    else if (target.includes('doc')) setActiveView('docs');
                    else if (target.includes('land') || target.includes('over'))
                      setActiveView('landing');
                    setCommandPaletteOpen(false);
                  }
                }}
              />
              <kbd className="px-1.5 py-0.5 text-[10px] text-[#64748B] bg-[#151821] border border-[#1E222D] rounded-[3px]">
                ESC
              </kbd>
            </div>
            <div className="p-2 space-y-1">
              <button
                onClick={() => {
                  setActiveView('landing');
                  setCommandPaletteOpen(false);
                }}
                className="w-full flex items-center justify-between px-3 py-2 rounded-[4px] hover:bg-[#151821] text-[#94A3B8] hover:text-[#F1F5F9] cursor-pointer text-left"
              >
                <span>Jump to Architecture Overview</span>
                <span className="text-[#64748B]">View</span>
              </button>
              <button
                onClick={() => {
                  setActiveView('playground');
                  setCommandPaletteOpen(false);
                }}
                className="w-full flex items-center justify-between px-3 py-2 rounded-[4px] hover:bg-[#151821] text-[#94A3B8] hover:text-[#F1F5F9] cursor-pointer text-left"
              >
                <span>Open In-Browser WASM Playground</span>
                <span className="text-[#00E599]">WASM</span>
              </button>
              <button
                onClick={() => {
                  setActiveView('docs');
                  setCommandPaletteOpen(false);
                }}
                className="w-full flex items-center justify-between px-3 py-2 rounded-[4px] hover:bg-[#151821] text-[#94A3B8] hover:text-[#F1F5F9] cursor-pointer text-left"
              >
                <span>Browse Rule Presets & Schemas</span>
                <span className="text-[#38BDF8]">Docs</span>
              </button>
            </div>
          </div>
        </div>
      )}

      {/* TACTICAL FOOTER */}
      <footer className="w-full border-t border-[#1E222D] bg-[#060709] py-6 mt-auto">
        <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 flex flex-col sm:flex-row items-center justify-between gap-4 font-mono text-xs text-[#64748B]">
          <div className="flex items-center gap-3">
            <Shield className="w-4 h-4 text-[#FF6B35]" />
            <span>ARCHON AST SENTINEL • MIT OR Apache-2.0 Dual License</span>
          </div>
          <div className="flex items-center gap-4">
            <span className="tabular-nums">Copyright &copy; 2026 WantedChip</span>
            <span>•</span>
            <span className="text-[#00E599] flex items-center gap-1">
              <span className="w-1.5 h-1.5 rounded-full bg-[#00E599]" />
              WASM Engine Ready
            </span>
          </div>
        </div>
      </footer>
    </div>
  );
};

export default App;
