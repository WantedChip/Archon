import React, { useState, useMemo, useRef, useEffect } from 'react';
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
import { createHeadingSlugger, stripHeadingMarkdown } from '../../docs';

export interface DocViewerProps {
  markdown: string;
  className?: string;
  onNavigateHeading?: (id: string) => void;
}

/**
 * Validates link URLs against an explicit safe allowlist.
 * Disallows `javascript:`, `data:`, `vbscript:`, and protocol-relative `//` URLs.
 */
function sanitizeHref(rawHref?: string): string | null {
  if (!rawHref) return null;
  const trimmed = rawHref.trim();
  if (!trimmed) return null;

  // Reject control characters and whitespace-obfuscated schemes
  // eslint-disable-next-line no-control-regex
  if (/[\u0000-\u001F\u007F]/.test(trimmed)) return null;

  if (trimmed.startsWith('#')) return trimmed;
  if (trimmed.startsWith('/') && !trimmed.startsWith('//')) return trimmed;
  if (trimmed.startsWith('./') || trimmed.startsWith('../')) return trimmed;

  try {
    const parsed = new URL(trimmed);
    const protocol = parsed.protocol.toLowerCase();
    if (protocol === 'http:' || protocol === 'https:' || protocol === 'mailto:') {
      return parsed.href;
    }
    return null;
  } catch {
    return null;
  }
}

/**
 * Renders Prism.tokenize output recursively as safe React elements (no innerHTML).
 */
function renderPrismTokens(
  tokens: (string | Prism.Token)[],
  keyPrefix: string
): React.ReactNode[] {
  return tokens.map((tok, idx) => {
    const key = `${keyPrefix}-${idx}`;
    if (typeof tok === 'string') {
      return <React.Fragment key={key}>{tok}</React.Fragment>;
    }
    const aliases = Array.isArray(tok.alias)
      ? tok.alias.join(' ')
      : tok.alias || '';
    const cls = `token ${tok.type}${aliases ? ` ${aliases}` : ''}`;
    if (typeof tok.content === 'string') {
      return (
        <span key={key} className={cls}>
          {tok.content}
        </span>
      );
    }
    if (Array.isArray(tok.content)) {
      return (
        <span key={key} className={cls}>
          {renderPrismTokens(tok.content, key)}
        </span>
      );
    }
    return (
      <span key={key} className={cls}>
        {renderPrismTokens([tok.content], key)}
      </span>
    );
  });
}

function tokenizeCode(code: string, lang?: string): React.ReactNode[] {
  const cleanLang = (lang || '').toLowerCase().trim();
  const aliasMap: Record<string, string> = {
    js: 'javascript',
    ts: 'typescript',
    tsx: 'typescript',
    sh: 'bash',
    shell: 'bash',
    yml: 'yaml',
    rs: 'rust',
  };
  const resolved = aliasMap[cleanLang] || cleanLang;
  const grammar = Prism.languages[resolved];

  if (!grammar) {
    return [<React.Fragment key="plain">{code}</React.Fragment>];
  }

  try {
    const tokens = Prism.tokenize(code, grammar);
    return renderPrismTokens(tokens, resolved);
  } catch {
    return [<React.Fragment key="fallback">{code}</React.Fragment>];
  }
}

/**
 * Renders marked inline tokens safely as React elements without dangerouslySetInnerHTML.
 */
function renderInlineTokens(
  tokens: Tokens.Generic[] | undefined,
  keyPrefix: string
): React.ReactNode[] {
  if (!tokens || tokens.length === 0) return [];

  return tokens.map((token, idx) => {
    const key = `${keyPrefix}-${idx}`;
    switch (token.type) {
      case 'text': {
        const textTok = token as Tokens.Text;
        if (textTok.tokens && textTok.tokens.length > 0) {
          return (
            <React.Fragment key={key}>
              {renderInlineTokens(textTok.tokens, key)}
            </React.Fragment>
          );
        }
        return <React.Fragment key={key}>{decodeHtmlEntities(textTok.text)}</React.Fragment>;
      }
      case 'escape': {
        const escTok = token as Tokens.Escape;
        return <React.Fragment key={key}>{escTok.text}</React.Fragment>;
      }
      case 'strong': {
        const strongTok = token as Tokens.Strong;
        return (
          <strong key={key} className="font-semibold text-[#F1F5F9]">
            {strongTok.tokens
              ? renderInlineTokens(strongTok.tokens, key)
              : strongTok.text}
          </strong>
        );
      }
      case 'em': {
        const emTok = token as Tokens.Em;
        return (
          <em key={key} className="italic text-[#E2E8F0]">
            {emTok.tokens ? renderInlineTokens(emTok.tokens, key) : emTok.text}
          </em>
        );
      }
      case 'del': {
        const delTok = token as Tokens.Del;
        return (
          <del key={key} className="line-through text-[#64748B]">
            {delTok.tokens ? renderInlineTokens(delTok.tokens, key) : delTok.text}
          </del>
        );
      }
      case 'codespan': {
        const codeTok = token as Tokens.Codespan;
        return (
          <code
            key={key}
            className="px-1.5 py-0.5 rounded-[3px] bg-[#151821] border border-[#1E222D] text-[#E2E8F0] font-mono text-[12px]"
          >
            {decodeHtmlEntities(codeTok.text)}
          </code>
        );
      }
      case 'br':
        return <br key={key} />;
      case 'link': {
        const linkTok = token as Tokens.Link;
        const safeHref = sanitizeHref(linkTok.href);
        const children = linkTok.tokens
          ? renderInlineTokens(linkTok.tokens, key)
          : linkTok.text;
        if (!safeHref) {
          return <span key={key}>{children}</span>;
        }
        const isExternal = /^https?:/i.test(safeHref);
        return (
          <a
            key={key}
            href={safeHref}
            title={linkTok.title || undefined}
            target={isExternal ? '_blank' : undefined}
            rel={isExternal ? 'noopener noreferrer' : undefined}
            className="text-[#38BDF8] hover:text-[#7DD3FC] underline underline-offset-2 decoration-[#38BDF8]/40 hover:decoration-[#38BDF8] transition-colors"
          >
            {children}
          </a>
        );
      }
      case 'image': {
        const imgTok = token as Tokens.Image;
        const safeSrc = sanitizeHref(imgTok.href);
        if (!safeSrc) {
          return <span key={key}>{imgTok.text}</span>;
        }
        return (
          <img
            key={key}
            src={safeSrc}
            alt={imgTok.text || ''}
            title={imgTok.title || undefined}
            className="max-w-full rounded-[6px] border border-[#1E222D] my-2"
          />
        );
      }
      case 'html': {
        // Render raw HTML strictly as escaped literal text to eliminate XSS
        const htmlTok = token as Tokens.HTML;
        return <React.Fragment key={key}>{htmlTok.text}</React.Fragment>;
      }
      default: {
        const rawText = 'text' in token && typeof token.text === 'string'
          ? token.text
          : token.raw;
        return <React.Fragment key={key}>{rawText}</React.Fragment>;
      }
    }
  });
}

function decodeHtmlEntities(text: string): string {
  return text
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#39;|&#039;/g, "'")
    .replace(/&copy;/g, '\u00A9');
}

function renderInlineMarkdown(markdown: string, keyPrefix: string): React.ReactNode[] {
  const inlineTokens = marked.Lexer.lexInline(markdown);
  return renderInlineTokens(inlineTokens, keyPrefix);
}

/**
 * High-Contrast Code Block Component with Copy Action and Line Numbers
 */
export const DocCodeBlock: React.FC<{ code: string; language?: string }> = ({
  code,
  language = 'text',
}) => {
  const [copied, setCopied] = useState(false);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    return () => {
      if (timerRef.current) clearTimeout(timerRef.current);
    };
  }, []);

  const cleanCode = code.trim();
  const lines = cleanCode.split('\n');
  const highlightedNodes = useMemo(
    () => tokenizeCode(cleanCode, language),
    [cleanCode, language]
  );

  const handleCopy = async () => {
    try {
      if (!navigator.clipboard?.writeText) return;
      await navigator.clipboard.writeText(cleanCode);
      setCopied(true);
      if (timerRef.current) clearTimeout(timerRef.current);
      timerRef.current = setTimeout(() => setCopied(false), 2000);
    } catch {
      setCopied(false);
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
          type="button"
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
          <code>{highlightedNodes}</code>
        </pre>
      </div>
    </div>
  );
};

/**
 * Kinetic Sentinel Alert Component
 */
const DocAlert: React.FC<{
  type: 'note' | 'tip' | 'important' | 'warning' | 'caution';
  content: string;
}> = ({ type, content }) => {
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
  const blockTokens = useMemo(() => marked.lexer(content), [content]);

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
      <div className="text-[#94A3B8] font-sans text-sm pl-6 space-y-1">
        {blockTokens.map((tok, idx) => {
          if (tok.type === 'paragraph') {
            const p = tok as Tokens.Paragraph;
            return (
              <p key={idx}>
                {p.tokens
                  ? renderInlineTokens(p.tokens, `alert-${idx}`)
                  : renderInlineMarkdown(p.text, `alert-${idx}`)}
              </p>
            );
          }
          if (tok.type === 'list') {
            const list = tok as Tokens.List;
            const ListTag = list.ordered ? 'ol' : 'ul';
            return (
              <ListTag
                key={idx}
                className={`space-y-1 pl-4 ${list.ordered ? 'list-decimal' : 'list-disc'}`}
              >
                {list.items.map((item, iIdx) => (
                  <li key={iIdx}>{renderInlineMarkdown(item.text, `alert-li-${idx}-${iIdx}`)}</li>
                ))}
              </ListTag>
            );
          }
          if (tok.type === 'text') {
            return <p key={idx}>{renderInlineMarkdown(tok.text, `alert-t-${idx}`)}</p>;
          }
          return null;
        })}
      </div>
    </div>
  );
};

export const DocViewer: React.FC<DocViewerProps> = ({
  markdown,
  className = '',
  onNavigateHeading,
}) => {
  const tokens = useMemo(() => marked.lexer(markdown), [markdown]);
  const nextSlug = createHeadingSlugger();

  const renderListItems = (items: Tokens.ListItem[], keyPrefix: string): React.ReactNode[] =>
    items.map((item, itemIdx) => {
      const itemKey = `${keyPrefix}-item-${itemIdx}`;
      const childTokens = item.tokens || [];
      return (
        <li key={itemKey} className="pl-1 leading-relaxed marker:text-[#FF6B35]">
          {childTokens.length > 0
            ? childTokens.map((child, cIdx) => {
                const cKey = `${itemKey}-c-${cIdx}`;
                if (child.type === 'text') {
                  const textChild = child as Tokens.Text;
                  return (
                    <React.Fragment key={cKey}>
                      {textChild.tokens
                        ? renderInlineTokens(textChild.tokens, cKey)
                        : renderInlineMarkdown(textChild.text, cKey)}
                    </React.Fragment>
                  );
                }
                if (child.type === 'paragraph') {
                  const pChild = child as Tokens.Paragraph;
                  return (
                    <p key={cKey} className="my-1">
                      {pChild.tokens
                        ? renderInlineTokens(pChild.tokens, cKey)
                        : renderInlineMarkdown(pChild.text, cKey)}
                    </p>
                  );
                }
                return renderToken(child, cIdx, cKey);
              })
            : renderInlineMarkdown(item.text, itemKey)}
        </li>
      );
    });

  const renderToken = (
    token: Tokens.Generic,
    index: number,
    keyPrefix = 'tok'
  ): React.ReactNode => {
    const key = `${keyPrefix}-${index}`;
    switch (token.type) {
      case 'heading': {
        const headingToken = token as Tokens.Heading;
        const plainText = stripHeadingMarkdown(headingToken.text);
        const id = nextSlug(headingToken.text);
        const headingChildren = headingToken.tokens
          ? renderInlineTokens(headingToken.tokens, key)
          : renderInlineMarkdown(headingToken.text, key);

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
            <div key={key} id={id} className="doc-anchor pb-4 border-b border-[#1E222D] mb-6">
              <h1 className="font-display text-2xl sm:text-3xl font-bold tracking-tight text-[#F1F5F9] flex items-center justify-between group">
                <span>{headingChildren}</span>
                <a
                  href={`#${id}`}
                  onClick={handleAnchorClick}
                  className="opacity-0 group-hover:opacity-100 focus:opacity-100 text-[#64748B] hover:text-[#FF6B35] transition-opacity ml-2"
                  aria-label={`Link to ${plainText}`}
                >
                  <Hash className="w-5 h-5" />
                </a>
              </h1>
            </div>
          );
        }

        if (headingToken.depth === 2) {
          return (
            <div key={key} id={id} className="doc-anchor mt-10 mb-4 pt-4 border-t border-[#1E222D]/60">
              <h2 className="font-display text-xl font-bold tracking-tight text-[#F1F5F9] flex items-center group">
                <span>{headingChildren}</span>
                <a
                  href={`#${id}`}
                  onClick={handleAnchorClick}
                  className="opacity-0 group-hover:opacity-100 focus:opacity-100 text-[#64748B] hover:text-[#FF6B35] transition-opacity ml-2"
                  aria-label={`Link to ${plainText}`}
                >
                  <Hash className="w-4 h-4" />
                </a>
              </h2>
            </div>
          );
        }

        if (headingToken.depth === 3) {
          return (
            <div key={key} id={id} className="doc-anchor mt-6 mb-3">
              <h3 className="font-display text-base font-semibold text-[#F1F5F9] flex items-center group">
                <span>{headingChildren}</span>
                <a
                  href={`#${id}`}
                  onClick={handleAnchorClick}
                  className="opacity-0 group-hover:opacity-100 focus:opacity-100 text-[#64748B] hover:text-[#FF6B35] transition-opacity ml-2"
                  aria-label={`Link to ${plainText}`}
                >
                  <Hash className="w-3.5 h-3.5" />
                </a>
              </h3>
            </div>
          );
        }

        return (
          <h4
            key={key}
            id={id}
            className="doc-anchor font-display text-sm font-semibold text-[#E2E8F0] mt-4 mb-2"
          >
            {headingChildren}
          </h4>
        );
      }

      case 'paragraph': {
        const pToken = token as Tokens.Paragraph;
        return (
          <p key={key} className="text-sm font-sans text-[#94A3B8] leading-relaxed my-3">
            {pToken.tokens
              ? renderInlineTokens(pToken.tokens, key)
              : renderInlineMarkdown(pToken.text, key)}
          </p>
        );
      }

      case 'code': {
        const codeToken = token as Tokens.Code;
        return (
          <DocCodeBlock
            key={key}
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
          return <DocAlert key={key} type={alertType} content={match[2]} />;
        }

        return (
          <blockquote
            key={key}
            className="border-l-2 border-[#FF6B35] pl-4 py-1 my-4 italic text-sm text-[#94A3B8] bg-[#0E1015]/60 rounded-r-[4px]"
          >
            {bqToken.tokens
              ? bqToken.tokens.map((child, cIdx) => renderToken(child, cIdx, `${key}-bq`))
              : renderInlineMarkdown(text, key)}
          </blockquote>
        );
      }

      case 'table': {
        const tableToken = token as Tokens.Table;
        return (
          <div
            key={key}
            className="my-6 overflow-x-auto rounded-[6px] border border-[#1E222D] bg-[#0A0C10]"
          >
            <table className="w-full text-left border-collapse font-sans text-xs">
              <thead>
                <tr className="border-b border-[#1E222D] bg-[#0E1015]">
                  {tableToken.header.map((col, cIdx) => (
                    <th
                      key={`${key}-th-${cIdx}`}
                      className="px-4 py-2.5 font-mono text-[11px] font-semibold text-[#F1F5F9] uppercase tracking-wider"
                    >
                      {col.tokens
                        ? renderInlineTokens(col.tokens, `${key}-th-${cIdx}`)
                        : renderInlineMarkdown(col.text, `${key}-th-${cIdx}`)}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody className="divide-y divide-[#1E222D]/60 font-sans">
                {tableToken.rows.map((row, rIdx) => (
                  <tr
                    key={`${key}-tr-${rIdx}`}
                    className="hover:bg-[#151821]/40 transition-colors"
                  >
                    {row.map((cell, cellIdx) => (
                      <td
                        key={`${key}-td-${rIdx}-${cellIdx}`}
                        className="px-4 py-2.5 text-[#94A3B8] align-top"
                      >
                        {cell.tokens
                          ? renderInlineTokens(cell.tokens, `${key}-td-${rIdx}-${cellIdx}`)
                          : renderInlineMarkdown(cell.text, `${key}-td-${rIdx}-${cellIdx}`)}
                      </td>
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
        if (listToken.ordered) {
          return (
            <ol
              key={key}
              start={typeof listToken.start === 'number' ? listToken.start : undefined}
              className="space-y-2 my-3 pl-5 list-decimal text-sm text-[#94A3B8]"
            >
              {renderListItems(listToken.items, key)}
            </ol>
          );
        }
        return (
          <ul key={key} className="space-y-2 my-3 pl-5 list-disc text-sm text-[#94A3B8]">
            {renderListItems(listToken.items, key)}
          </ul>
        );
      }

      case 'html':
        return (
          <pre
            key={key}
            className="my-3 text-xs font-mono text-[#64748B] whitespace-pre-wrap"
          >
            {(token as Tokens.HTML).text}
          </pre>
        );

      case 'hr':
        return <hr key={key} className="border-[#1E222D] my-8" />;

      default:
        return null;
    }
  };

  return (
    <div className={`doc-content font-sans text-sm text-[#94A3B8] ${className}`}>
      {tokens.map((token, idx) => renderToken(token, idx, 'root'))}
    </div>
  );
};
