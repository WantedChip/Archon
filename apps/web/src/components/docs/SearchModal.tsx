import React, { useState, useEffect, useRef, useMemo } from 'react';
import { Search, X, Hash, BookOpen, ArrowRight, CornerDownLeft } from 'lucide-react';
import {
  DOC_ARTICLES,
  DocArticle,
  createHeadingSlugger,
  stripHeadingMarkdown,
} from '../../docs';

export interface SearchResult {
  article: DocArticle;
  sectionId?: string;
  sectionTitle?: string;
  snippet: string;
  matchType: 'title' | 'tag' | 'heading' | 'content';
}

export interface SearchModalProps {
  isOpen: boolean;
  onClose: () => void;
  onSelectResult: (slug: string, sectionId?: string) => void;
}

export const SearchModal: React.FC<SearchModalProps> = ({
  isOpen,
  onClose,
  onSelectResult,
}) => {
  const [query, setQuery] = useState('');
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);

  // Auto-focus input and restore focus on close
  useEffect(() => {
    if (isOpen) {
      previousFocusRef.current = document.activeElement as HTMLElement | null;
      setQuery('');
      setSelectedIndex(0);
      const timer = setTimeout(() => inputRef.current?.focus(), 20);
      return () => clearTimeout(timer);
    } else if (previousFocusRef.current) {
      previousFocusRef.current.focus();
      previousFocusRef.current = null;
    }
  }, [isOpen]);

  // Global escape and focus trap
  useEffect(() => {
    if (!isOpen) return;

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
        return;
      }

      if (e.key === 'Tab' && dialogRef.current) {
        const focusable = dialogRef.current.querySelectorAll<HTMLElement>(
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
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [isOpen, onClose]);

  // Search indexing and filtering logic with shared deduplicated heading slugger
  const results = useMemo<SearchResult[]>(() => {
    const cleanQuery = query.trim().toLowerCase();
    if (!cleanQuery) return [];

    interface ScoredHit extends SearchResult {
      score: number;
    }

    const searchHits: ScoredHit[] = [];

    for (const article of DOC_ARTICLES) {
      if (article.title.toLowerCase().includes(cleanQuery)) {
        searchHits.push({
          article,
          snippet: article.description,
          matchType: 'title',
          score: 100,
        });
      }

      const matchedTag = article.tags.find((t) => t.toLowerCase().includes(cleanQuery));
      if (
        matchedTag &&
        !searchHits.some((h) => h.article.slug === article.slug && h.matchType === 'title')
      ) {
        let tagScore = 80;
        if (article.description.toLowerCase().includes(cleanQuery)) {
          tagScore += 25;
        }
        searchHits.push({
          article,
          snippet: `Tagged with #${matchedTag} • ${article.description}`,
          matchType: 'tag',
          score: tagScore,
        });
      }

      const nextSlug = createHeadingSlugger();
      let inCodeFence = false;
      const lines = article.markdown.split('\n');
      for (const line of lines) {
        const trimmed = line.trim();
        if (trimmed.startsWith('```')) {
          inCodeFence = !inCodeFence;
          continue;
        }
        if (inCodeFence) continue;

        const match = trimmed.match(/^(#{1,3})\s+(.+)$/);
        if (!match) continue;
        const level = match[1].length;
        const sectionId = nextSlug(match[2]);
        if (level < 2) continue;

        const headerText = stripHeadingMarkdown(match[2]);
        if (headerText.toLowerCase().includes(cleanQuery)) {
          searchHits.push({
            article,
            sectionId,
            sectionTitle: headerText,
            snippet: `Section: ${headerText} in ${article.title}`,
            matchType: 'heading',
            score: 60,
          });
        }
      }

      if (!searchHits.some((h) => h.article.slug === article.slug)) {
        const lowerMd = article.markdown.toLowerCase();
        const pos = lowerMd.indexOf(cleanQuery);
        if (pos !== -1) {
          const start = Math.max(0, pos - 40);
          const end = Math.min(article.markdown.length, pos + cleanQuery.length + 60);
          const rawSnippet = article.markdown
            .slice(start, end)
            .replace(/[#*`_]/g, ' ')
            .replace(/\s+/g, ' ');

          searchHits.push({
            article,
            snippet: `...${rawSnippet}...`,
            matchType: 'content',
            score: 20,
          });
        }
      }
    }

    return searchHits.sort((a, b) => b.score - a.score).slice(0, 10);
  }, [query]);

  useEffect(() => {
    setSelectedIndex(0);
  }, [results]);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (results.length === 0) return;

    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setSelectedIndex((prev) => (prev + 1) % results.length);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setSelectedIndex((prev) => (prev - 1 + results.length) % results.length);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const selected = results[selectedIndex];
      if (selected) {
        onSelectResult(selected.article.slug, selected.sectionId);
        onClose();
      }
    }
  };

  if (!isOpen) return null;

  const quickPicks = [
    { label: 'check', query: 'check' },
    { label: 'baseline', query: 'baseline' },
    { label: 'clean architecture', query: 'clean' },
    { label: 'lsp setup', query: 'lsp' },
    { label: 'sarif report', query: 'sarif' },
    { label: 'rule schema', query: 'schema' },
  ];

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Documentation Search Modal"
      className="fixed inset-0 z-50 bg-[#08090C]/80 backdrop-blur-sm flex items-start justify-center pt-16 sm:pt-24 px-4"
      onClick={onClose}
    >
      <div
        ref={dialogRef}
        className="w-full max-w-xl bg-[#0E1015] border border-[#2D3445] rounded-[8px] shadow-tactile overflow-hidden font-mono text-xs flex flex-col max-h-[80vh]"
        onClick={(e) => e.stopPropagation()}
        data-testid="search-modal-container"
      >
        {/* Search Input Bar */}
        <div className="flex items-center px-3.5 py-3 border-b border-[#1E222D] bg-[#060709] gap-2.5">
          <Search className="w-4 h-4 text-[#FF6B35] shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={handleKeyDown}
            aria-label="Search documentation"
            placeholder="Search documentation, rules, CLI flags, presets..."
            className="w-full bg-transparent text-[#F1F5F9] placeholder-[#64748B] focus:outline-none text-xs font-mono"
            data-testid="search-modal-input"
          />
          {query ? (
            <button
              type="button"
              onClick={() => setQuery('')}
              className="p-1 text-[#64748B] hover:text-[#F1F5F9] cursor-pointer"
              aria-label="Clear search input"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          ) : (
            <kbd className="hidden sm:inline-flex px-1.5 py-0.5 text-[10px] text-[#64748B] bg-[#151821] border border-[#1E222D] rounded-[3px]">
              ESC
            </kbd>
          )}
        </div>

        {/* Results List */}
        <div
          ref={listRef}
          className="overflow-y-auto p-2 space-y-1 divide-y divide-[#1E222D]/40"
        >
          {query.trim() === '' ? (
            <div className="p-4 space-y-3">
              <span className="font-mono text-[10px] uppercase tracking-wider text-[#64748B] block">
                Quick Navigation Suggestions
              </span>
              <div className="flex flex-wrap gap-2">
                {quickPicks.map((pick) => (
                  <button
                    key={pick.label}
                    type="button"
                    onClick={() => setQuery(pick.query)}
                    className="px-2.5 py-1 rounded-[4px] bg-[#151821] hover:bg-[#1E222D] border border-[#1E222D] text-[#94A3B8] hover:text-[#F1F5F9] font-mono text-[11px] cursor-pointer transition-colors"
                  >
                    {pick.label}
                  </button>
                ))}
              </div>
            </div>
          ) : results.length === 0 ? (
            <div className="p-6 text-center space-y-2">
              <span className="text-[#64748B] block font-sans text-sm">
                No documentation matches found for "{query}".
              </span>
              <span className="text-[11px] text-[#475569] block font-mono">
                Try searching for 'check', 'rules', 'clean', or 'baseline'.
              </span>
            </div>
          ) : (
            results.map((hit, idx) => {
              const isSelected = idx === selectedIndex;
              return (
                <button
                  key={`${hit.article.slug}-${hit.sectionId || 'main'}-${idx}`}
                  type="button"
                  onClick={() => {
                    onSelectResult(hit.article.slug, hit.sectionId);
                    onClose();
                  }}
                  onMouseEnter={() => setSelectedIndex(idx)}
                  onFocus={() => setSelectedIndex(idx)}
                  className={`w-full pt-1.5 pb-2 px-3 rounded-[4px] cursor-pointer transition-all duration-75 text-left flex items-start justify-between gap-3 ${
                    isSelected
                      ? 'bg-[#151821] border border-[#FF6B35]/40 text-[#F1F5F9] shadow-tactile'
                      : 'border border-transparent hover:bg-[#12151D] text-[#94A3B8]'
                  }`}
                  data-testid="search-result-item"
                >
                  <div className="space-y-1 min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      {hit.sectionTitle ? (
                        <Hash className="w-3.5 h-3.5 text-[#38BDF8] shrink-0" />
                      ) : (
                        <BookOpen className="w-3.5 h-3.5 text-[#FF6B35] shrink-0" />
                      )}
                      <span className="font-semibold text-xs text-[#F1F5F9] truncate font-display">
                        {hit.sectionTitle || hit.article.title}
                      </span>
                      <span className="text-[9px] uppercase px-1.5 py-0.5 rounded-[2px] bg-[#0E1015] border border-[#1E222D] text-[#64748B] shrink-0">
                        {hit.article.category}
                      </span>
                    </div>

                    <p className="text-[11px] font-sans text-[#64748B] line-clamp-1 truncate">
                      {hit.snippet}
                    </p>
                  </div>

                  <div className="shrink-0 flex items-center gap-1 text-[10px] text-[#64748B] pt-1">
                    {isSelected ? (
                      <span className="text-[#00E599] flex items-center gap-1">
                        <CornerDownLeft className="w-3 h-3" />
                        Jump
                      </span>
                    ) : (
                      <ArrowRight className="w-3 h-3 opacity-40" />
                    )}
                  </div>
                </button>
              );
            })
          )}
        </div>

        {/* Modal Footer Hotkeys */}
        <div className="px-3 py-2 bg-[#060709] border-t border-[#1E222D] flex items-center justify-between text-[10px] text-[#64748B] select-none">
          <div className="flex items-center gap-3">
            <span>
              <kbd className="px-1 py-0.5 bg-[#151821] border border-[#1E222D] rounded-[2px] text-[#94A3B8]">
                ↑
              </kbd>{' '}
              <kbd className="px-1 py-0.5 bg-[#151821] border border-[#1E222D] rounded-[2px] text-[#94A3B8]">
                ↓
              </kbd>{' '}
              navigate
            </span>
            <span>
              <kbd className="px-1 py-0.5 bg-[#151821] border border-[#1E222D] rounded-[2px] text-[#94A3B8]">
                ↵
              </kbd>{' '}
              select
            </span>
          </div>
          <span>Archon Sentinel Search</span>
        </div>
      </div>
    </div>
  );
};
