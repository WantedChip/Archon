import React, { useState, useMemo } from 'react';
import {
  Copy,
  Check,
  Terminal,
  Hash,
  Info,
  AlertTriangle,
  AlertCircle,
  Sparkles,
  ShieldAlert,
} from 'lucide-react';
import { marked, Tokens } from 'marked';
import Prism from 'prismjs';
import 'prismjs/components/prism-json';
import 'prismjs/components/prism-bash';
import 'prismjs/components/prism-yaml';
import 'prismjs/components/prism-typescript';
import 'prismjs/components/prism-rust';
import 'prismjs/components/prism-toml';

export interface DocViewerProps {
  markdown: string;
  className?: string;
  onNavigateHeading?: (id: string) => void;
}

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#039;');
}

function highlightSyntax(code: string, lang?: string): string {
  const cleanLang = (lang || '').toLowerCase().trim();
  const aliasMap: Record<string, string> = {
    js: 'javascript',
    ts: 'typescript',
    sh: 'bash',
    shell: 'bash',
    yml: 'yaml',
    rs: 'rust',
  };
  const resolved = aliasMap[cleanLang] || cleanLang;
  const grammar = Prism.languages[resolved];

  if (!grammar) {
    return escapeHtml(code);
  }

  try {
    return Prism.highlight(code, grammar, resolved);
  } catch {
    return escapeHtml(code);
  }
}

/**
 * High-Contrast Code Block Component with Copy Action and Line Numbers
 */
export const DocCodeBlock: React.FC<{ code: string; language?: string }> = ({
  code,
  language = 'text',
}) => {
  const [copied, setCopied] = useState(false);

  const cleanCode = code.trim();
  const lines = cleanCode.split('\n');
  const highlighted = useMemo(
    () => highlightSyntax(cleanCode, language),
    [cleanCode, language]
  );

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(cleanCode);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      // Fallback
    }
  };

  return (
    <div
      className="my-5 rounded-[8px] bg-[#060709] border border-[#1E222D] terminal-rim overflow-hidden font-mono text-xs shadow-tactile"
      data-component="doc-code-block"
    >
      {/* Code Header Bar */}
      <div className="flex items-center justify-between px-3 py-2 bg-[#0E1015] border-b border-[#1E222D] select-none">
        <div className="flex items-center gap-2">
          <div className="flex items-center gap-1.5 mr-1">
            <span className="w-2.5 h-2.5 rounded-full bg-[#FF4D4D]/80 inline-block" />
            <span className="w-2.5 h-2.5 rounded-full bg-[#FBBF24]/80 inline-block" />
            <span className="w-2.5 h-2.5 rounded-full bg-[#00E599]/80 inline-block" />
          </div>
          <div className="flex items-center gap-1.5 text-[#94A3B8]">
            <Terminal className="w-3.5 h-3.5 text-[#FF6B35]" />
            <span className="text-[10px] font-semibold text-[#64748B] uppercase px-1.5 py-0.5 rounded-[2px] bg-[#151821] border border-[#1E222D]">
              {language.toUpperCase() || 'CODE'}
            </span>
            <span className="text-[11px] text-[#64748B] tabular-nums">
              ({lines.length} {lines.length === 1 ? 'line' : 'lines'})
            </span>
          </div>
        </div>

        <button
          onClick={handleCopy}
          className="flex items-center gap-1.5 px-2.5 py-1 rounded-[4px] bg-[#151821] hover:bg-[#1C202C] border border-[#1E222D] hover:border-[#2D3445] text-[#94A3B8] hover:text-[#F1F5F9] transition-all duration-100 cursor-pointer shadow-tactile"
          title="Copy to clipboard"
          aria-label="Copy code block"
        >
          {copied ? (
            <>
              <Check className="w-3 h-3 text-[#00E599]" />
              <span className="text-[10px] text-[#00E599] font-medium">COPIED</span>
            </>
          ) : (
            <>
              <Copy className="w-3 h-3" />
              <span className="text-[10px]">COPY</span>
            </>
          )}
        </button>
      </div>

      {/* Code Content with Line Gutter */}
      <div className="p-3 overflow-x-auto flex text-[#F1F5F9]">
        <div className="select-none pr-3 text-right text-[#64748B] flex flex-col font-mono text-xs tabular-nums border-r border-[#1E222D]/60 mr-3">
          {lines.map((_, idx) => (
            <span key={idx} className="leading-6">
              {idx + 1}
            </span>
          ))}
        </div>
        <pre className="flex-1 overflow-x-auto leading-6 font-mono text-xs">
          <code dangerouslySetInnerHTML={{ __html: highlighted }} />
        </pre>
      </div>
    </div>
  );
};

/**
 * Kinetic Sentinel Alert Component
 */
const DocAlert: React.FC<{ type: 'note' | 'tip' | 'important' | 'warning' | 'caution'; content: string }> = ({
  type,
  content,
}) => {
  const configs = {
    note: {
      border: 'border-[#38BDF8]/40',
      bg: 'bg-[#38BDF8]/5',
      badge: 'text-[#38BDF8] border-[#38BDF8]/30 bg-[#38BDF8]/10',
      icon: <Info className="w-4 h-4 text-[#38BDF8]" />,
      label: 'NOTE',
    },
    tip: {
      border: 'border-[#00E599]/40',
      bg: 'bg-[#00E599]/5',
      badge: 'text-[#00E599] border-[#00E599]/30 bg-[#00E599]/10',
      icon: <Sparkles className="w-4 h-4 text-[#00E599]" />,
      label: 'TIP',
    },
    important: {
      border: 'border-[#FF6B35]/40',
      bg: 'bg-[#FF6B35]/5',
      badge: 'text-[#FF6B35] border-[#FF6B35]/30 bg-[#FF6B35]/10',
      icon: <AlertCircle className="w-4 h-4 text-[#FF6B35]" />,
      label: 'IMPORTANT',
    },
    warning: {
      border: 'border-[#FBBF24]/40',
      bg: 'bg-[#FBBF24]/5',
      badge: 'text-[#FBBF24] border-[#FBBF24]/30 bg-[#FBBF24]/10',
      icon: <AlertTriangle className="w-4 h-4 text-[#FBBF24]" />,
      label: 'WARNING',
    },
    caution: {
      border: 'border-[#FF4D4D]/40',
      bg: 'bg-[#FF4D4D]/5',
      badge: 'text-[#FF4D4D] border-[#FF4D4D]/30 bg-[#FF4D4D]/10',
      icon: <ShieldAlert className="w-4 h-4 text-[#FF4D4D]" />,
      label: 'CAUTION',
    },
  };

  const config = configs[type] || configs.note;
  const parsedHtml = marked.parseInline(content) as string;

  return (
    <div
      className={`my-5 p-4 rounded-[6px] border ${config.border} ${config.bg} space-y-2 text-sm leading-relaxed`}
      data-component="doc-alert"
    >
      <div className="flex items-center gap-2">
        {config.icon}
        <span
          className={`font-mono text-[10px] font-bold tracking-wider px-1.5 py-0.5 rounded-[3px] border ${config.badge}`}
        >
          {config.label}
        </span>
      </div>
      <div
        className="text-[#94A3B8] font-sans text-sm pl-6"
        dangerouslySetInnerHTML={{ __html: parsedHtml }}
      />
    </div>
  );
};

export const DocViewer: React.FC<DocViewerProps> = ({
  markdown,
  className = '',
  onNavigateHeading,
}) => {
  const tokens = useMemo(() => marked.lexer(markdown), [markdown]);
  const headingIdCounts = new Map<string, number>();

  const renderToken = (token: Tokens.Generic, index: number): React.ReactNode => {
    switch (token.type) {
      case 'heading': {
        const headingToken = token as Tokens.Heading;
        const text = headingToken.text.replace(/[*_`]/g, '');
        let id = text
          .toLowerCase()
          .replace(/[^\w\s-]/g, '')
          .replace(/\s+/g, '-');

        const count = headingIdCounts.get(id) || 0;
        headingIdCounts.set(id, count + 1);
        if (count > 0) {
          id = `${id}-${count}`;
        }

        const handleAnchorClick = (e: React.MouseEvent) => {
          e.preventDefault();
          const target = document.getElementById(id);
          if (target) {
            target.scrollIntoView({ behavior: 'smooth' });
            window.history.pushState(null, '', `#${id}`);
          }
          if (onNavigateHeading) {
            onNavigateHeading(id);
          }
        };

        if (headingToken.depth === 1) {
          return (
            <div key={index} id={id} className="doc-anchor pb-4 border-b border-[#1E222D] mb-6">
              <h1 className="font-display text-2xl sm:text-3xl font-bold tracking-tight text-[#F1F5F9] flex items-center justify-between group">
                <span>{headingToken.text}</span>
                <a
                  href={`#${id}`}
                  onClick={handleAnchorClick}
                  className="opacity-0 group-hover:opacity-100 text-[#64748B] hover:text-[#FF6B35] transition-opacity ml-2"
                  aria-label={`Link to ${text}`}
                >
                  <Hash className="w-5 h-5" />
                </a>
              </h1>
            </div>
          );
        }

        if (headingToken.depth === 2) {
          return (
            <div key={index} id={id} className="doc-anchor mt-10 mb-4 pt-4 border-t border-[#1E222D]/60">
              <h2 className="font-display text-xl font-bold tracking-tight text-[#F1F5F9] flex items-center group">
                <span dangerouslySetInnerHTML={{ __html: marked.parseInline(headingToken.text) as string }} />
                <a
                  href={`#${id}`}
                  onClick={handleAnchorClick}
                  className="opacity-0 group-hover:opacity-100 text-[#64748B] hover:text-[#FF6B35] transition-opacity ml-2"
                  aria-label={`Link to ${text}`}
                >
                  <Hash className="w-4 h-4" />
                </a>
              </h2>
            </div>
          );
        }

        if (headingToken.depth === 3) {
          return (
            <div key={index} id={id} className="doc-anchor mt-6 mb-3">
              <h3 className="font-display text-base font-semibold text-[#F1F5F9] flex items-center group">
                <span dangerouslySetInnerHTML={{ __html: marked.parseInline(headingToken.text) as string }} />
                <a
                  href={`#${id}`}
                  onClick={handleAnchorClick}
                  className="opacity-0 group-hover:opacity-100 text-[#64748B] hover:text-[#FF6B35] transition-opacity ml-2"
                  aria-label={`Link to ${text}`}
                >
                  <Hash className="w-3.5 h-3.5" />
                </a>
              </h3>
            </div>
          );
        }

        return (
          <h4
            key={index}
            id={id}
            className="doc-anchor font-display text-sm font-semibold text-[#E2E8F0] mt-4 mb-2"
            dangerouslySetInnerHTML={{ __html: marked.parseInline(headingToken.text) as string }}
          />
        );
      }

      case 'paragraph': {
        const pToken = token as Tokens.Paragraph;
        const inlineHtml = marked.parseInline(pToken.text) as string;
        return (
          <p
            key={index}
            className="text-sm font-sans text-[#94A3B8] leading-relaxed my-3"
            dangerouslySetInnerHTML={{ __html: inlineHtml }}
          />
        );
      }

      case 'code': {
        const codeToken = token as Tokens.Code;
        return (
          <DocCodeBlock
            key={index}
            code={codeToken.text}
            language={codeToken.lang || 'bash'}
          />
        );
      }

      case 'blockquote': {
        const bqToken = token as Tokens.Blockquote;
        const text = bqToken.text.trim();

        const match = text.match(/^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*\n?([\s\S]*)$/i);
        if (match) {
          const alertType = match[1].toLowerCase() as
            | 'note'
            | 'tip'
            | 'important'
            | 'warning'
            | 'caution';
          const content = match[2];
          return <DocAlert key={index} type={alertType} content={content} />;
        }

        return (
          <blockquote
            key={index}
            className="border-l-2 border-[#FF6B35] pl-4 py-1 my-4 italic text-sm text-[#94A3B8] bg-[#0E1015]/60 rounded-r-[4px]"
            dangerouslySetInnerHTML={{ __html: marked.parseInline(text) as string }}
          />
        );
      }

      case 'table': {
        const tableToken = token as Tokens.Table;
        return (
          <div
            key={index}
            className="my-6 overflow-x-auto rounded-[6px] border border-[#1E222D] bg-[#0A0C10]"
          >
            <table className="w-full text-left border-collapse font-sans text-xs">
              <thead>
                <tr className="border-b border-[#1E222D] bg-[#0E1015]">
                  {tableToken.header.map((col, cIdx) => (
                    <th
                      key={cIdx}
                      className="px-4 py-2.5 font-mono text-[11px] font-semibold text-[#F1F5F9] uppercase tracking-wider"
                    >
                      {col.text}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody className="divide-y divide-[#1E222D]/60 font-sans">
                {tableToken.rows.map((row, rIdx) => (
                  <tr
                    key={rIdx}
                    className="hover:bg-[#151821]/40 transition-colors"
                  >
                    {row.map((cell, cellIdx) => (
                      <td
                        key={cellIdx}
                        className="px-4 py-2.5 text-[#94A3B8] align-top"
                        dangerouslySetInnerHTML={{
                          __html: marked.parseInline(cell.text) as string,
                        }}
                      />
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        );
      }

      case 'list': {
        const listToken = token as Tokens.List;
        return listToken.ordered ? (
          <ol key={index} className="space-y-2 my-3 pl-4 list-decimal text-sm text-[#94A3B8]">
            {listToken.items.map((item, itemIdx) => (
              <li
                key={itemIdx}
                className="pl-1 leading-relaxed"
                dangerouslySetInnerHTML={{
                  __html: marked.parseInline(item.text) as string,
                }}
              />
            ))}
          </ol>
        ) : (
          <ul key={index} className="space-y-2 my-3 pl-4 list-disc text-sm text-[#94A3B8]">
            {listToken.items.map((item, itemIdx) => (
              <li
                key={itemIdx}
                className="pl-1 leading-relaxed marker:text-[#FF6B35]"
                dangerouslySetInnerHTML={{
                  __html: marked.parseInline(item.text) as string,
                }}
              />
            ))}
          </ul>
        );
      }

      case 'hr':
        return <hr key={index} className="border-[#1E222D] my-8" />;

      default:
        return null;
    }
  };

  return (
    <div className={`doc-content font-sans text-sm text-[#94A3B8] ${className}`}>
      {tokens.map((token, idx) => renderToken(token, idx))}
    </div>
  );
};
