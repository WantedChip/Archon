import React, { useState, useEffect } from 'react';
import { Shield, ExternalLink, Menu, X, Command } from 'lucide-react';
import { TelemetryBadge } from './ui/TelemetryBadge';

export type NavView = 'landing' | 'playground' | 'docs';

export interface NavbarProps {
  activeView: NavView;
  onSelectView: (view: NavView) => void;
  onOpenCommandPalette?: () => void;
}

export const Navbar: React.FC<NavbarProps> = ({
  activeView,
  onSelectView,
  onOpenCommandPalette,
}) => {
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);

  const navItems: { id: NavView; label: string }[] = [
    { id: 'landing', label: 'Overview' },
    { id: 'playground', label: 'Playground' },
    { id: 'docs', label: 'Architecture Docs' },
  ];

  // Close mobile drawer on Escape
  useEffect(() => {
    if (!mobileMenuOpen) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setMobileMenuOpen(false);
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [mobileMenuOpen]);

  return (
    <header className="sticky top-0 z-50 w-full border-b border-[#1E222D] bg-[#08090C]/90 backdrop-blur-md">
      <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 h-14 flex items-center justify-between">
        {/* Brand / Logo */}
        <div className="flex items-center gap-6">
          <button
            type="button"
            onClick={() => onSelectView('landing')}
            className="flex items-center gap-2.5 text-left group focus:outline-none focus-visible:ring-1 focus-visible:ring-[#FF6B35] rounded-[4px] p-1 -m-1 cursor-pointer"
            aria-label="Archon Home"
          >
            <div className="relative flex items-center justify-center w-7 h-7 bg-[#0E1015] border border-[#FF6B35]/50 group-hover:border-[#FF6B35] rounded-[4px] shadow-tactile transition-colors">
              <Shield className="w-4 h-4 text-[#FF6B35]" />
              <span className="absolute -top-0.5 -right-0.5 w-1.5 h-1.5 bg-[#00E599] rounded-full" />
            </div>
            <div className="flex flex-col">
              <span className="font-display font-bold text-sm tracking-wider text-[#F1F5F9] group-hover:text-[#FF6B35] transition-colors">
                ARCHON
              </span>
              <span className="font-mono text-[9px] text-[#64748B] tracking-widest uppercase">
                v1.0.0 SENTINEL
              </span>
            </div>
          </button>

          <div className="hidden md:flex items-center">
            <TelemetryBadge status="success" size="xs" dot pulse label="AST SENTINEL ONLINE" />
          </div>
        </div>

        {/* Desktop Navigation Links */}
        <nav
          aria-label="Primary navigation"
          className="hidden md:flex items-center gap-1 font-mono text-xs"
        >
          {navItems.map((item) => {
            const isActive = activeView === item.id;
            return (
              <button
                key={item.id}
                type="button"
                aria-current={isActive ? 'page' : undefined}
                onClick={() => onSelectView(item.id)}
                className={`px-3 py-1.5 rounded-[4px] transition-all duration-100 ease-out cursor-pointer ${
                  isActive
                    ? 'bg-[#151821] text-[#F1F5F9] font-medium border border-[#2D3445] shadow-tactile'
                    : 'text-[#94A3B8] hover:text-[#F1F5F9] hover:bg-[#0E1015]'
                }`}
              >
                {item.label}
              </button>
            );
          })}

          <a
            href="https://github.com/WantedChip/archon"
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center gap-1.5 px-3 py-1.5 text-[#94A3B8] hover:text-[#F1F5F9] hover:bg-[#0E1015] rounded-[4px] transition-colors ml-1"
          >
            <span>GitHub</span>
            <ExternalLink className="w-3 h-3" />
          </a>
        </nav>

        {/* Right Action: Command Palette Chip & Mobile Toggle */}
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onOpenCommandPalette}
            className="flex items-center gap-2 px-2.5 py-1 rounded-[4px] bg-[#0E1015] hover:bg-[#151821] border border-[#1E222D] hover:border-[#2D3445] text-[#94A3B8] hover:text-[#F1F5F9] transition-all duration-100 cursor-pointer shadow-tactile"
            aria-label="Open Command Palette"
          >
            <Command className="w-3.5 h-3.5 text-[#FF6B35]" />
            <span className="hidden sm:inline font-mono text-[11px]">Command Deck</span>
            <kbd className="hidden sm:inline-flex items-center px-1.5 py-0.5 text-[10px] font-mono text-[#64748B] bg-[#151821] border border-[#1E222D] rounded-[3px]">
              ⌘K
            </kbd>
          </button>

          <button
            type="button"
            onClick={() => setMobileMenuOpen((prev) => !prev)}
            className="md:hidden p-1.5 rounded-[4px] text-[#94A3B8] hover:text-[#F1F5F9] hover:bg-[#151821] border border-transparent hover:border-[#1E222D] cursor-pointer"
            aria-label="Toggle Navigation Menu"
            aria-expanded={mobileMenuOpen}
            aria-controls="mobile-nav-drawer"
          >
            {mobileMenuOpen ? <X className="w-5 h-5" /> : <Menu className="w-5 h-5" />}
          </button>
        </div>
      </div>

      {/* Mobile Menu Drawer */}
      {mobileMenuOpen && (
        <nav
          id="mobile-nav-drawer"
          aria-label="Mobile navigation"
          className="md:hidden border-t border-[#1E222D] bg-[#0E1015] px-4 pt-3 pb-4 space-y-2"
        >
          <div className="pb-2 border-b border-[#1E222D]">
            <TelemetryBadge status="success" size="xs" dot pulse label="AST SENTINEL ONLINE" />
          </div>
          <div className="flex flex-col space-y-1 font-mono text-xs">
            {navItems.map((item) => {
              const isActive = activeView === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  aria-current={isActive ? 'page' : undefined}
                  onClick={() => {
                    onSelectView(item.id);
                    setMobileMenuOpen(false);
                  }}
                  className={`text-left px-3 py-2 rounded-[4px] cursor-pointer ${
                    isActive
                      ? 'bg-[#151821] text-[#FF6B35] font-semibold border border-[#2D3445]'
                      : 'text-[#94A3B8] hover:text-[#F1F5F9] hover:bg-[#151821]'
                  }`}
                >
                  {item.label}
                </button>
              );
            })}
            <a
              href="https://github.com/WantedChip/archon"
              target="_blank"
              rel="noopener noreferrer"
              className="flex items-center justify-between px-3 py-2 text-[#94A3B8] hover:text-[#F1F5F9] hover:bg-[#151821] rounded-[4px]"
            >
              <span>GitHub</span>
              <ExternalLink className="w-3 h-3" />
            </a>
          </div>
        </nav>
      )}
    </header>
  );
};
