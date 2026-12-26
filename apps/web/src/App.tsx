import React, { useState, useEffect, useCallback, useRef } from 'react';
import { Shield, Terminal } from 'lucide-react';
import { Navbar, NavView } from './components/Navbar';
import { Landing } from './pages/Landing';
import { Playground } from './pages/Playground';
import { Docs } from './pages/Docs';
import { getDocArticle } from './docs';

interface RouteState {
  view: NavView;
  docsSlug: string;
  presetId: string;
  scrollToBenchmarks?: boolean;
}

function parseLocation(): RouteState {
  const pathname = (window.location.pathname || '/').replace(/\/+$/, '') || '/';
  const params = new URLSearchParams(window.location.search);
  const presetParam = params.get('preset') || 'cleanArchitecture';

  if (pathname === '/playground') {
    return { view: 'playground', docsSlug: 'getting-started', presetId: presetParam };
  }
  if (pathname === '/docs') {
    return { view: 'docs', docsSlug: 'getting-started', presetId: 'cleanArchitecture' };
  }
  if (pathname.startsWith('/docs/')) {
    const slug = pathname.slice('/docs/'.length);
    const valid = getDocArticle(slug)?.slug || 'getting-started';
    return { view: 'docs', docsSlug: valid, presetId: 'cleanArchitecture' };
  }
  if (pathname === '/benchmarks') {
    return {
      view: 'landing',
      docsSlug: 'getting-started',
      presetId: 'cleanArchitecture',
      scrollToBenchmarks: true,
    };
  }
  return { view: 'landing', docsSlug: 'getting-started', presetId: 'cleanArchitecture' };
}

interface PaletteCommand {
  id: string;
  label: string;
  tag: string;
  tagColor: string;
  keywords: string;
  action: () => void;
}

export const App: React.FC = () => {
  const initialRoute = parseLocation();
  const [activeView, setActiveView] = useState<NavView>(initialRoute.view);
  const [docsSlug, setDocsSlug] = useState<string>(initialRoute.docsSlug);
  const [playgroundPresetId, setPlaygroundPresetId] = useState<string>(initialRoute.presetId);
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [docsSearchOpen, setDocsSearchOpen] = useState(false);
  const [paletteQuery, setPaletteQuery] = useState('');
  const [paletteSelectedIdx, setPaletteSelectedIdx] = useState(0);

  const paletteInputRef = useRef<HTMLInputElement>(null);
  const paletteDialogRef = useRef<HTMLDivElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);

  const navigate = useCallback(
    (view: NavView, opts?: { slug?: string; presetId?: string; replace?: boolean }) => {
      const nextSlug = opts?.slug || 'getting-started';
      const nextPreset = opts?.presetId || 'cleanArchitecture';

      setActiveView(view);
      if (view === 'docs') {
        setDocsSlug(nextSlug);
      }
      if (view === 'playground') {
        setPlaygroundPresetId(nextPreset);
      }

      let nextPath = '/';
      if (view === 'playground') {
        nextPath =
          opts?.presetId && opts.presetId !== 'cleanArchitecture'
            ? `/playground?preset=${encodeURIComponent(opts.presetId)}`
            : '/playground';
      } else if (view === 'docs') {
        nextPath = `/docs/${encodeURIComponent(nextSlug)}`;
      }

      try {
        if (opts?.replace) {
          window.history.replaceState(null, '', nextPath);
        } else {
          window.history.pushState(null, '', nextPath);
        }
      } catch {
        // Safe fallback in restricted environments
      }
    },
    []
  );

  // Sync browser back/forward navigation
  useEffect(() => {
    const handlePopState = () => {
      const route = parseLocation();
      setActiveView(route.view);
      setDocsSlug(route.docsSlug);
      setPlaygroundPresetId(route.presetId);
      if (route.scrollToBenchmarks) {
        setTimeout(() => {
          document.getElementById('benchmarks')?.scrollIntoView({ behavior: 'smooth' });
        }, 50);
      }
    };
    window.addEventListener('popstate', handlePopState);

    if (initialRoute.scrollToBenchmarks) {
      setTimeout(() => {
        document.getElementById('benchmarks')?.scrollIntoView({ behavior: 'smooth' });
      }, 50);
    }

    return () => window.removeEventListener('popstate', handlePopState);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Unified global ⌘K / Ctrl+K handler (single modal at a time!)
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        if (activeView === 'docs') {
          setCommandPaletteOpen(false);
          setDocsSearchOpen((prev) => !prev);
        } else {
          setDocsSearchOpen(false);
          setCommandPaletteOpen((prev) => !prev);
        }
        return;
      }
      if (e.key === 'Escape' && commandPaletteOpen) {
        e.preventDefault();
        setCommandPaletteOpen(false);
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [activeView, commandPaletteOpen]);

  // Focus management & Tab trap for Command Palette
  useEffect(() => {
    if (commandPaletteOpen) {
      previousFocusRef.current = document.activeElement as HTMLElement | null;
      setPaletteQuery('');
      setPaletteSelectedIdx(0);
      const t = setTimeout(() => paletteInputRef.current?.focus(), 20);
      return () => clearTimeout(t);
    } else if (previousFocusRef.current) {
      previousFocusRef.current.focus();
      previousFocusRef.current = null;
    }
  }, [commandPaletteOpen]);

  useEffect(() => {
    if (!commandPaletteOpen) return;
    const handleTrap = (e: KeyboardEvent) => {
      if (e.key !== 'Tab' || !paletteDialogRef.current) return;
      const focusable = paletteDialogRef.current.querySelectorAll<HTMLElement>(
        'a[href], button:not([disabled]), input:not([disabled]), [tabindex]:not([tabindex="-1"])'
      );
      if (focusable.length === 0) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    };
    window.addEventListener('keydown', handleTrap);
    return () => window.removeEventListener('keydown', handleTrap);
  }, [commandPaletteOpen]);

  const commands: PaletteCommand[] = [
    {
      id: 'landing',
      label: 'Jump to Architecture Overview',
      tag: 'View',
      tagColor: 'text-[#64748B]',
      keywords: 'landing overview home',
      action: () => navigate('landing'),
    },
    {
      id: 'playground',
      label: 'Open Interactive Playground (Client-Side Simulation)',
      tag: 'Sim',
      tagColor: 'text-[#00E599]',
      keywords: 'playground sandbox simulation try',
      action: () => navigate('playground'),
    },
    {
      id: 'docs',
      label: 'Browse Rule Presets & Schemas',
      tag: 'Docs',
      tagColor: 'text-[#38BDF8]',
      keywords: 'docs documentation schema rules presets cli',
      action: () => navigate('docs', { slug: 'getting-started' }),
    },
    {
      id: 'installation',
      label: 'Installation Guide & Target Matrix',
      tag: 'Install',
      tagColor: 'text-[#FF6B35]',
      keywords: 'install binary sha256 cargo build source',
      action: () => navigate('docs', { slug: 'installation' }),
    },
    {
      id: 'privacy',
      label: 'Zero-Telemetry & Privacy Policy',
      tag: 'Security',
      tagColor: 'text-[#00E599]',
      keywords: 'privacy security telemetry csp air-gapped',
      action: () => navigate('docs', { slug: 'privacy' }),
    },
  ];

  const filteredCommands = commands.filter((cmd) => {
    const q = paletteQuery.trim().toLowerCase();
    if (!q) return true;
    return cmd.label.toLowerCase().includes(q) || cmd.keywords.includes(q);
  });

  useEffect(() => {
    setPaletteSelectedIdx(0);
  }, [paletteQuery]);

  return (
    <div className="min-h-screen flex flex-col bg-[#08090C] text-[#F1F5F9]">
      <Navbar
        activeView={activeView}
        onSelectView={(view) => navigate(view)}
        onOpenCommandPalette={() => {
          setDocsSearchOpen(false);
          setCommandPaletteOpen(true);
        }}
      />

      <main className="flex-1 max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-8 w-full">
        {activeView === 'landing' && (
          <Landing
            onLaunchPlayground={() => navigate('playground')}
            onOpenDocs={(slug) => navigate('docs', { slug: slug || 'getting-started' })}
          />
        )}

        {activeView === 'playground' && (
          <Playground initialPresetId={playgroundPresetId} />
        )}

        {activeView === 'docs' && (
          <Docs
            initialSlug={docsSlug}
            isSearchOpen={docsSearchOpen}
            onSearchOpenChange={setDocsSearchOpen}
            onSlugChange={(slug) => navigate('docs', { slug })}
            onNavigatePlayground={(presetId) => navigate('playground', { presetId })}
          />
        )}
      </main>

      {/* TACTICAL COMMAND PALETTE MODAL (⌘K) */}
      {commandPaletteOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Command Palette"
          className="fixed inset-0 z-50 bg-[#08090C]/80 backdrop-blur-sm flex items-start justify-center pt-20 px-4"
          onClick={() => setCommandPaletteOpen(false)}
        >
          <div
            ref={paletteDialogRef}
            className="w-full max-w-lg bg-[#0E1015] border border-[#2D3445] rounded-[8px] shadow-tactile overflow-hidden font-mono text-xs"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center px-3 py-2.5 border-b border-[#1E222D] bg-[#060709]">
              <Terminal className="w-4 h-4 text-[#FF6B35] mr-2 shrink-0" />
              <input
                ref={paletteInputRef}
                type="text"
                value={paletteQuery}
                onChange={(e) => setPaletteQuery(e.target.value)}
                aria-label="Command palette search"
                placeholder="Type a command or jump to view (landing, playground, docs, privacy)..."
                className="w-full bg-transparent text-[#F1F5F9] placeholder-[#64748B] focus:outline-none text-xs"
                onKeyDown={(e) => {
                  if (e.key === 'ArrowDown' && filteredCommands.length > 0) {
                    e.preventDefault();
                    setPaletteSelectedIdx((prev) => (prev + 1) % filteredCommands.length);
                  } else if (e.key === 'ArrowUp' && filteredCommands.length > 0) {
                    e.preventDefault();
                    setPaletteSelectedIdx(
                      (prev) => (prev - 1 + filteredCommands.length) % filteredCommands.length
                    );
                  } else if (e.key === 'Enter' && filteredCommands.length > 0) {
                    e.preventDefault();
                    filteredCommands[paletteSelectedIdx]?.action();
                    setCommandPaletteOpen(false);
                  }
                }}
              />
              <kbd className="px-1.5 py-0.5 text-[10px] text-[#64748B] bg-[#151821] border border-[#1E222D] rounded-[3px]">
                ESC
              </kbd>
            </div>
            <div className="p-2 space-y-1">
              {filteredCommands.length === 0 ? (
                <div className="px-3 py-4 text-center text-[#64748B]">
                  No commands match &ldquo;{paletteQuery}&rdquo;
                </div>
              ) : (
                filteredCommands.map((cmd, idx) => (
                  <button
                    key={cmd.id}
                    type="button"
                    onClick={() => {
                      cmd.action();
                      setCommandPaletteOpen(false);
                    }}
                    onMouseEnter={() => setPaletteSelectedIdx(idx)}
                    className={`w-full flex items-center justify-between px-3 py-2 rounded-[4px] cursor-pointer text-left transition-colors ${
                      idx === paletteSelectedIdx
                        ? 'bg-[#151821] text-[#F1F5F9] border border-[#FF6B35]/40'
                        : 'text-[#94A3B8] hover:text-[#F1F5F9] hover:bg-[#151821] border border-transparent'
                    }`}
                  >
                    <span>{cmd.label}</span>
                    <span className={cmd.tagColor}>{cmd.tag}</span>
                  </button>
                ))
              )}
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
          <div className="flex flex-wrap items-center gap-4">
            <button
              type="button"
              onClick={() => navigate('docs', { slug: 'getting-started' })}
              className="text-[#94A3B8] hover:text-[#F1F5F9] transition-colors cursor-pointer"
            >
              Documentation
            </button>
            <span>•</span>
            <button
              type="button"
              onClick={() => navigate('docs', { slug: 'privacy' })}
              className="text-[#94A3B8] hover:text-[#F1F5F9] transition-colors cursor-pointer"
            >
              Privacy &amp; Security
            </button>
            <span>•</span>
            <span className="tabular-nums">Copyright &copy; 2026 WantedChip</span>
            <span>•</span>
            <span className="text-[#00E599] flex items-center gap-1">
              <span className="w-1.5 h-1.5 rounded-full bg-[#00E599]" />
              Client-Side Simulation Ready
            </span>
          </div>
        </div>
      </footer>
    </div>
  );
};

export default App;
