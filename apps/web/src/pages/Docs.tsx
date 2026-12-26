import React, { useState, useEffect, useRef } from 'react';
import {
  BookOpen,
  Search,
  Code2,
  ExternalLink,
  ChevronRight,
  ChevronLeft,
  Share2,
  Check,
  Play,
  Layers,
  Terminal,
  Cpu,
  Shield,
} from 'lucide-react';
import {
  DOC_ARTICLES,
  DocArticle,
  getDocArticle,
  extractTableOfContents,
  TocItem,
} from '../docs';
import { DocViewer } from '../components/docs/DocViewer';
import { SearchModal } from '../components/docs/SearchModal';
import { HairlineCard, CommandHeader } from '../components/ui';

export interface DocsProps {
  onOpenPlayground?: (presetId?: string) => void;
  onNavigatePlayground?: (presetId?: string) => void;
  onSlugChange?: (slug: string) => void;
  initialSlug?: string;
  isSearchOpen?: boolean;
  onSearchOpenChange?: (open: boolean) => void;
}

export const Docs: React.FC<DocsProps> = ({
  onOpenPlayground,
  onNavigatePlayground,
  onSlugChange,
  initialSlug = 'getting-started',
  isSearchOpen: controlledSearchOpen,
  onSearchOpenChange,
}) => {
  const launchPlayground = onOpenPlayground || onNavigatePlayground;
  const [activeSlug, setActiveSlug] = useState<string>(initialSlug);
  const [uncontrolledSearchOpen, setUncontrolledSearchOpen] = useState(false);
  const [copiedLink, setCopiedLink] = useState(false);
  const [activeHeadingId, setActiveHeadingId] = useState<string>('');
  const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const isSearchOpen = controlledSearchOpen ?? uncontrolledSearchOpen;
  const setSearchOpen = (open: boolean) => {
    if (onSearchOpenChange) {
      onSearchOpenChange(open);
    } else {
      setUncontrolledSearchOpen(open);
    }
  };

  useEffect(() => {
    return () => {
      if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
    };
  }, []);

  const currentArticle: DocArticle =
    getDocArticle(activeSlug) || DOC_ARTICLES[0];

  const tocItems: TocItem[] = extractTableOfContents(currentArticle.markdown);

  // Sync initialSlug when changed from parent / URL navigation
  useEffect(() => {
    if (initialSlug && initialSlug !== activeSlug) {
      setActiveSlug(initialSlug);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialSlug]);

  // Listen to hash changes in URL
  useEffect(() => {
    const hash = window.location.hash.replace('#', '');
    if (hash) {
      setActiveHeadingId(hash);
      const elem = document.getElementById(hash);
      if (elem) {
        const t = setTimeout(() => elem.scrollIntoView({ behavior: 'smooth' }), 100);
        return () => clearTimeout(t);
      }
    }
  }, [activeSlug]);

  const handleSelectArticle = (slug: string, sectionId?: string) => {
    setActiveSlug(slug);
    onSlugChange?.(slug);
    if (sectionId) {
      setActiveHeadingId(sectionId);
      setTimeout(() => {
        const elem = document.getElementById(sectionId);
        if (elem) {
          elem.scrollIntoView({ behavior: 'smooth' });
          window.history.pushState(null, '', `/docs/${slug}#${sectionId}`);
        }
      }, 100);
    } else {
      try {
        window.scrollTo({ top: 0, behavior: 'smooth' });
      } catch {
        // jsdom fallback
      }
    }
  };

  const handleCopyLink = async () => {
    try {
      if (!navigator.clipboard?.writeText) return;
      await navigator.clipboard.writeText(window.location.href);
      setCopiedLink(true);
      if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
      copyTimerRef.current = setTimeout(() => setCopiedLink(false), 2000);
    } catch {
      setCopiedLink(false);
    }
  };

  const categories = [
    {
      name: 'Getting Started',
      icon: <BookOpen className="w-3.5 h-3.5 text-[#38BDF8]" />,
      articles: DOC_ARTICLES.filter((a) => a.category === 'Getting Started'),
    },
    {
      name: 'Core Concepts',
      icon: <Layers className="w-3.5 h-3.5 text-[#00E599]" />,
      articles: DOC_ARTICLES.filter((a) => a.category === 'Core Concepts'),
    },
    {
      name: 'Tooling & CI',
      icon: <Terminal className="w-3.5 h-3.5 text-[#FF6B35]" />,
      articles: DOC_ARTICLES.filter((a) => a.category === 'Tooling & CI'),
    },
    {
      name: 'Compliance & Security',
      icon: <Shield className="w-3.5 h-3.5 text-[#00E599]" />,
      articles: DOC_ARTICLES.filter((a) => a.category === 'Compliance & Security'),
    },
  ];

  const currentIndex = DOC_ARTICLES.findIndex((a) => a.slug === activeSlug);
  const prevArticle = currentIndex > 0 ? DOC_ARTICLES[currentIndex - 1] : null;
  const nextArticle =
    currentIndex < DOC_ARTICLES.length - 1 ? DOC_ARTICLES[currentIndex + 1] : null;

  return (
    <div className="space-y-6" data-testid="docs-page">
      {/* Top Banner / Command Header (as="h2" so article h1 is the single page h1) */}
      <CommandHeader
        as="h2"
        eyebrow="TECHNICAL SPECIFICATION & GUIDES"
        title="Architecture Documentation Hub"
        description="Reference for configuration schemas, layer rules, preset patterns, CLI commands, and CI automation."
        actions={
          <button
            type="button"
            onClick={() => setSearchOpen(true)}
            className="flex items-center gap-2 px-3 py-1.5 rounded-[4px] bg-[#0E1015] hover:bg-[#151821] border border-[#1E222D] hover:border-[#2D3445] text-[#94A3B8] hover:text-[#F1F5F9] transition-all cursor-pointer shadow-tactile font-mono text-xs"
            aria-label="Search documentation"
          >
            <Search className="w-3.5 h-3.5 text-[#FF6B35]" />
            <span className="hidden sm:inline">Search Documentation...</span>
            <span className="sm:hidden">Search</span>
            <kbd className="hidden sm:inline-flex px-1.5 py-0.5 text-[10px] font-mono text-[#64748B] bg-[#151821] border border-[#1E222D] rounded-[3px]">
              ⌘K
            </kbd>
          </button>
        }
      />

      {/* Featured Architectural Presets Quick Bar */}
      <div className="flex flex-wrap items-center gap-2 p-2.5 bg-[#0E1015] border border-[#1E222D] rounded-[6px] font-mono text-xs">
        <span className="text-[#64748B] text-[11px] uppercase tracking-wider flex items-center gap-1.5 mr-1">
          <Code2 className="w-3.5 h-3.5 text-[#FF6B35]" />
          <span>Architecture Presets:</span>
        </span>
        <button
          type="button"
          onClick={() => handleSelectArticle('architectural-presets', 'clean-architecture-preset')}
          className="px-2 py-1 rounded-[4px] bg-[#151821] hover:bg-[#1E222D] border border-[#1E222D] text-[#38BDF8] hover:text-[#F1F5F9] transition-colors cursor-pointer text-[11px]"
        >
          Clean Architecture Preset
        </button>
        <button
          type="button"
          onClick={() =>
            handleSelectArticle('architectural-presets', '2-hexagonal-architecture-ports-adapters')
          }
          className="px-2 py-1 rounded-[4px] bg-[#151821] hover:bg-[#1E222D] border border-[#1E222D] text-[#A855F7] hover:text-[#F1F5F9] transition-colors cursor-pointer text-[11px]"
        >
          Hexagonal Architecture Preset
        </button>
        <button
          type="button"
          onClick={() =>
            handleSelectArticle(
              'architectural-presets',
              '3-domain-driven-design-ddd-bounded-contexts'
            )
          }
          className="px-2 py-1 rounded-[4px] bg-[#151821] hover:bg-[#1E222D] border border-[#1E222D] text-[#00E599] hover:text-[#F1F5F9] transition-colors cursor-pointer text-[11px]"
        >
          DDD Bounded Contexts
        </button>
      </div>

      {/* Main Grid: Left Navigation Rail, Center Document, Right TOC Rail */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-8 items-start">
        <aside
          className="lg:col-span-3 sticky top-20 space-y-6"
          data-testid="docs-sidebar"
        >
          <div className="w-full">
            <button
              type="button"
              onClick={() => setSearchOpen(true)}
              className="w-full flex items-center justify-between px-3 py-2 bg-[#0E1015] hover:bg-[#151821] border border-[#1E222D] rounded-[6px] text-xs font-mono text-[#64748B] hover:text-[#94A3B8] transition-colors cursor-pointer"
            >
              <div className="flex items-center gap-2">
                <Search className="w-3.5 h-3.5 text-[#64748B]" />
                <span>Quick search...</span>
              </div>
              <kbd className="px-1 py-0.5 text-[9px] bg-[#151821] border border-[#1E222D] rounded-[3px]">
                ⌘K
              </kbd>
            </button>
          </div>

          <nav className="space-y-6 font-mono text-xs" aria-label="Documentation Navigation">
            {categories.map((cat) => (
              <div key={cat.name} className="space-y-2">
                <div className="flex items-center gap-2 text-[10px] font-bold uppercase tracking-wider text-[#64748B] px-2">
                  {cat.icon}
                  <span>{cat.name}</span>
                </div>
                <div className="space-y-0.5">
                  {cat.articles.map((article) => {
                    const isActive = article.slug === activeSlug;
                    return (
                      <button
                        key={article.slug}
                        type="button"
                        aria-current={isActive ? 'page' : undefined}
                        onClick={() => handleSelectArticle(article.slug)}
                        className={`w-full flex items-center justify-between px-3 py-2 rounded-[4px] text-left transition-all duration-75 cursor-pointer font-sans text-xs ${
                          isActive
                            ? 'bg-[#151821] text-[#F1F5F9] font-medium border-l-2 border-[#FF6B35] shadow-tactile'
                            : 'text-[#94A3B8] hover:text-[#F1F5F9] hover:bg-[#0E1015]'
                        }`}
                        data-testid={`nav-link-${article.slug}`}
                      >
                        <span className="truncate">{article.title}</span>
                        {isActive && (
                          <ChevronRight className="w-3.5 h-3.5 text-[#FF6B35] shrink-0 ml-1" />
                        )}
                      </button>
                    );
                  })}
                </div>
              </div>
            ))}
          </nav>

          <div className="p-3 bg-[#060709] border border-[#1E222D] rounded-[6px] space-y-1 font-mono text-[11px] text-[#64748B]">
            <div className="flex items-center justify-between text-[#94A3B8]">
              <span>SPECIFICATION</span>
              <span className="text-[#00E599]">v1.0.0</span>
            </div>
            <p className="text-[10px] leading-relaxed text-[#64748B]">
              Deterministic AST Sentinel with XXH3 incremental caching.
            </p>
          </div>
        </aside>

        <main
          className="lg:col-span-6 min-w-0 space-y-6"
          data-testid="docs-content-container"
        >
          <div className="flex items-center justify-between text-xs font-mono text-[#64748B] pb-3 border-b border-[#1E222D]">
            <div className="flex items-center gap-1.5 truncate">
              <span>Docs</span>
              <span>/</span>
              <span className="text-[#94A3B8]">{currentArticle.category}</span>
              <span>/</span>
              <span className="text-[#F1F5F9] font-medium truncate">
                {currentArticle.title}
              </span>
            </div>

            <div className="flex items-center gap-2 shrink-0">
              <span className="hidden sm:inline text-[11px] text-[#64748B]">
                {currentArticle.readTime}
              </span>
              <button
                type="button"
                onClick={handleCopyLink}
                className="flex items-center gap-1 px-2 py-1 rounded-[4px] bg-[#0E1015] hover:bg-[#151821] border border-[#1E222D] text-[#94A3B8] hover:text-[#F1F5F9] transition-colors cursor-pointer text-[11px]"
                title="Copy link to document"
                aria-label="Copy document link"
              >
                {copiedLink ? (
                  <>
                    <Check className="w-3 h-3 text-[#00E599]" />
                    <span className="text-[#00E599]">Copied</span>
                  </>
                ) : (
                  <>
                    <Share2 className="w-3 h-3" />
                    <span>Share</span>
                  </>
                )}
              </button>
            </div>
          </div>

          {activeSlug === 'architectural-presets' && launchPlayground && (
            <HairlineCard padding="md" className="bg-[#FF6B35]/5 border-[#FF6B35]/30">
              <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
                <div className="space-y-1">
                  <div className="flex items-center gap-2">
                    <Code2 className="w-4 h-4 text-[#FF6B35]" />
                    <span className="font-display font-semibold text-sm text-[#F1F5F9]">
                      Interactive Playground Ready
                    </span>
                  </div>
                  <p className="font-sans text-xs text-[#94A3B8]">
                    Try Clean Architecture, Hexagonal, and DDD presets in the client-side TypeScript
                    simulation playground with graph visualization.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => launchPlayground('cleanArchitecture')}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-[4px] bg-[#FF6B35] hover:bg-[#FF8252] text-[#08090C] font-mono font-semibold text-xs transition-colors shrink-0 cursor-pointer shadow-tactile"
                >
                  <Play className="w-3.5 h-3.5 fill-current" />
                  <span>Launch Playground</span>
                </button>
              </div>
            </HairlineCard>
          )}

          <div className="bg-[#0E1015] border border-[#1E222D] rounded-[8px] p-6 sm:p-8 shadow-tactile">
            <DocViewer
              markdown={currentArticle.markdown}
              onNavigateHeading={(id) => setActiveHeadingId(id)}
            />
          </div>

          <div className="flex items-center justify-between pt-6 border-t border-[#1E222D] font-mono text-xs">
            {prevArticle ? (
              <button
                type="button"
                onClick={() => handleSelectArticle(prevArticle.slug)}
                className="flex items-center gap-2 p-3 rounded-[6px] bg-[#0E1015] hover:bg-[#151821] border border-[#1E222D] hover:border-[#2D3445] text-[#94A3B8] hover:text-[#F1F5F9] transition-all text-left cursor-pointer group max-w-[45%]"
              >
                <ChevronLeft className="w-4 h-4 text-[#FF6B35] group-hover:-translate-x-0.5 transition-transform" />
                <div className="space-y-0.5 min-w-0">
                  <span className="text-[10px] text-[#64748B] block uppercase tracking-wider">
                    Previous
                  </span>
                  <span className="font-sans font-medium text-xs text-[#F1F5F9] truncate block">
                    {prevArticle.title}
                  </span>
                </div>
              </button>
            ) : (
              <div />
            )}

            {nextArticle && (
              <button
                type="button"
                onClick={() => handleSelectArticle(nextArticle.slug)}
                className="flex items-center gap-2 p-3 rounded-[6px] bg-[#0E1015] hover:bg-[#151821] border border-[#1E222D] hover:border-[#2D3445] text-[#94A3B8] hover:text-[#F1F5F9] transition-all text-right cursor-pointer group max-w-[45%]"
              >
                <div className="space-y-0.5 min-w-0">
                  <span className="text-[10px] text-[#64748B] block uppercase tracking-wider">
                    Next
                  </span>
                  <span className="font-sans font-medium text-xs text-[#F1F5F9] truncate block">
                    {nextArticle.title}
                  </span>
                </div>
                <ChevronRight className="w-4 h-4 text-[#FF6B35] group-hover:translate-x-0.5 transition-transform" />
              </button>
            )}
          </div>
        </main>

        <aside
          className="lg:col-span-3 sticky top-20 hidden lg:block space-y-6"
          data-testid="docs-toc"
        >
          <div className="space-y-3 font-mono text-xs">
            <span className="text-[10px] font-bold uppercase tracking-wider text-[#64748B] block">
              On This Page
            </span>
            {tocItems.length === 0 ? (
              <span className="text-[11px] text-[#475569]">No subsections</span>
            ) : (
              <ul className="space-y-1.5 border-l border-[#1E222D] pl-3">
                {tocItems.map((item, itemIdx) => {
                  const isCurrent = activeHeadingId === item.id;
                  return (
                    <li
                      key={`${item.id}-${itemIdx}`}
                      className={item.level === 3 ? 'pl-3' : ''}
                    >
                      <a
                        href={`#${item.id}`}
                        onClick={(e) => {
                          e.preventDefault();
                          const el = document.getElementById(item.id);
                          if (el) {
                            el.scrollIntoView({ behavior: 'smooth' });
                            window.history.pushState(null, '', `/docs/${activeSlug}#${item.id}`);
                            setActiveHeadingId(item.id);
                          }
                        }}
                        className={`block font-sans text-xs transition-colors truncate py-0.5 ${
                          isCurrent
                            ? 'text-[#FF6B35] font-semibold -ml-[13px] border-l-2 border-[#FF6B35] pl-2.5'
                            : 'text-[#94A3B8] hover:text-[#F1F5F9]'
                        }`}
                      >
                        {item.text}
                      </a>
                    </li>
                  );
                })}
              </ul>
            )}
          </div>

          <div className="p-4 bg-[#0E1015] border border-[#1E222D] rounded-[6px] space-y-3 font-mono text-xs">
            <span className="text-[10px] font-bold uppercase tracking-wider text-[#64748B] block">
              Developer Resources
            </span>
            <div className="space-y-2 font-sans text-xs">
              {launchPlayground && (
                <button
                  type="button"
                  onClick={() => launchPlayground()}
                  className="w-full flex items-center justify-between text-[#94A3B8] hover:text-[#00E599] transition-colors cursor-pointer text-left"
                >
                  <span className="flex items-center gap-1.5">
                    <Cpu className="w-3.5 h-3.5 text-[#00E599]" />
                    <span>Live Playground</span>
                  </span>
                  <ExternalLink className="w-3 h-3 opacity-60" />
                </button>
              )}
              <a
                href="https://github.com/WantedChip/archon"
                target="_blank"
                rel="noopener noreferrer"
                className="flex items-center justify-between text-[#94A3B8] hover:text-[#F1F5F9] transition-colors"
              >
                <span>GitHub Repository</span>
                <ExternalLink className="w-3 h-3 opacity-60" />
              </a>
              <a
                href="https://github.com/WantedChip/archon/issues"
                target="_blank"
                rel="noopener noreferrer"
                className="flex items-center justify-between text-[#94A3B8] hover:text-[#F1F5F9] transition-colors"
              >
                <span>Report an Issue</span>
                <ExternalLink className="w-3 h-3 opacity-60" />
              </a>
            </div>
          </div>
        </aside>
      </div>

      {/* Client-Side Documentation Search Modal */}
      <SearchModal
        isOpen={isSearchOpen}
        onClose={() => setSearchOpen(false)}
        onSelectResult={(slug, sectionId) => handleSelectArticle(slug, sectionId)}
      />
    </div>
  );
};

export default Docs;
