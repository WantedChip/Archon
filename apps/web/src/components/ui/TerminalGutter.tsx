import React, { useState } from 'react';
import { Copy, Check, Terminal } from 'lucide-react';

export interface TerminalGutterProps {
  code: string;
  language?: string;
  title?: string;
  showLineNumbers?: boolean;
  telemetry?: React.ReactNode;
  maxHeight?: string;
  className?: string;
}

export const TerminalGutter: React.FC<TerminalGutterProps> = ({
  code,
  language = 'bash',
  title = 'archon sentinel',
  showLineNumbers = true,
  telemetry,
  maxHeight = '400px',
  className = '',
}) => {
  const [copied, setCopied] = useState(false);

  const lines = code.trim().split('\n');

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      // Fallback
    }
  };

  return (
    <div
      className={`rounded-[8px] bg-[#060709] border border-[#1E222D] terminal-rim overflow-hidden font-mono text-xs ${className}`}
      data-component="terminal-gutter"
    >
      {/* Terminal Title Bar */}
      <div className="flex items-center justify-between px-3 py-2 bg-[#0E1015] border-b border-[#1E222D] select-none">
        <div className="flex items-center gap-2">
          {/* Traffic light / sentinel indicators */}
          <div className="flex items-center gap-1.5 mr-1">
            <span className="w-2.5 h-2.5 rounded-full bg-[#FF4D4D]/80 inline-block" />
            <span className="w-2.5 h-2.5 rounded-full bg-[#FBBF24]/80 inline-block" />
            <span className="w-2.5 h-2.5 rounded-full bg-[#00E599]/80 inline-block" />
          </div>
          <div className="flex items-center gap-1.5 text-[#94A3B8]">
            <Terminal className="w-3.5 h-3.5 text-[#FF6B35]" />
            <span className="font-medium text-[11px] tracking-wide text-[#F1F5F9]">{title}</span>
            {language && (
              <span className="text-[10px] text-[#64748B] uppercase px-1 py-0.5 rounded-[2px] bg-[#151821] border border-[#1E222D]">
                {language.toUpperCase()}
              </span>
            )}
          </div>
        </div>

        <div className="flex items-center gap-2">
          {telemetry}
          <button
            onClick={handleCopy}
            className="flex items-center gap-1 px-2 py-1 rounded-[4px] bg-[#151821] hover:bg-[#1C202C] border border-[#1E222D] hover:border-[#2D3445] text-[#94A3B8] hover:text-[#F1F5F9] transition-colors cursor-pointer"
            title="Copy to clipboard"
            aria-label="Copy terminal output"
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
      </div>

      {/* Code & Line Numbers Body */}
      <div
        className="overflow-x-auto overflow-y-auto p-3 text-[#F1F5F9] leading-relaxed"
        style={{ maxHeight }}
      >
        <table className="w-full border-collapse">
          <tbody>
            {lines.map((line, idx) => (
              <tr key={idx} className="hover:bg-[#151821]/40 transition-colors">
                {showLineNumbers && (
                  <td className="w-8 select-none pr-3 text-right text-[#64748B] font-mono text-[11px] align-top tabular-nums">
                    {idx + 1}
                  </td>
                )}
                <td className="font-mono text-xs whitespace-pre break-all pl-2">
                  {line || ' '}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
};
