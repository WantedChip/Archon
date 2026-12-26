import React, { useState, useRef, useEffect } from 'react';
import {
  FileCode,
  Settings,
  Plus,
  X,
  AlertTriangle,
  Copy,
  Check,
} from 'lucide-react';
import { TelemetryBadge } from '../ui/TelemetryBadge';
import { DiagnosticItem, normalizePath } from '../../services/archonEngine';

export interface EditorPaneProps {
  files: Record<string, string>;
  activeFile: string;
  diagnostics: DiagnosticItem[];
  highlightedLine?: number | null;
  onSelectFile: (path: string) => void;
  onChangeContent: (path: string, content: string) => void;
  onAddFile: (path: string, content?: string) => void;
  onRemoveFile: (path: string) => void;
}

export const EditorPane: React.FC<EditorPaneProps> = ({
  files,
  activeFile,
  diagnostics,
  highlightedLine,
  onSelectFile,
  onChangeContent,
  onAddFile,
  onRemoveFile,
}) => {
  const [newFileInputOpen, setNewFileInputOpen] = useState(false);
  const [newFileName, setNewFileName] = useState('');
  const [copied, setCopied] = useState(false);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const gutterRef = useRef<HTMLDivElement>(null);
  const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const tabRefs = useRef<(HTMLDivElement | null)[]>([]);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
    };
  }, []);

  const fileList = Object.keys(files);
  const currentContent = files[activeFile] ?? '';
  const lines = currentContent.split('\n');
  const normActive = normalizePath(activeFile);

  // Exact normalized path equality (avoid false positives from endsWith)
  const activeFileDiagnostics = diagnostics.filter(
    (d) => normalizePath(d.file) === normActive
  );

  const violatingLinesMap = new Map<number, DiagnosticItem[]>();
  for (const diag of activeFileDiagnostics) {
    const list = violatingLinesMap.get(diag.line) || [];
    list.push(diag);
    violatingLinesMap.set(diag.line, list);
  }

  const hasViolations = activeFileDiagnostics.length > 0;

  const handleScroll = (e: React.UIEvent<HTMLTextAreaElement>) => {
    if (gutterRef.current) {
      gutterRef.current.scrollTop = e.currentTarget.scrollTop;
    }
  };

  const handleCopy = async () => {
    try {
      if (!navigator.clipboard?.writeText) return;
      await navigator.clipboard.writeText(currentContent);
      setCopied(true);
      if (copyTimerRef.current) clearTimeout(copyTimerRef.current);
      copyTimerRef.current = setTimeout(() => setCopied(false), 2000);
    } catch {
      setCopied(false);
    }
  };

  const handleCreateFile = () => {
    if (newFileName.trim()) {
      const trimmed = newFileName.trim();
      onAddFile(trimmed, '// New architectural module\n');
      setNewFileName('');
      setNewFileInputOpen(false);
    }
  };

  const handleTabKeyDown = (e: React.KeyboardEvent, idx: number) => {
    if (fileList.length === 0) return;
    let nextIdx = -1;
    if (e.key === 'ArrowRight') nextIdx = (idx + 1) % fileList.length;
    else if (e.key === 'ArrowLeft') nextIdx = (idx - 1 + fileList.length) % fileList.length;
    else if (e.key === 'Home') nextIdx = 0;
    else if (e.key === 'End') nextIdx = fileList.length - 1;
    else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onSelectFile(fileList[idx]);
      return;
    }

    if (nextIdx >= 0) {
      e.preventDefault();
      onSelectFile(fileList[nextIdx]);
      tabRefs.current[nextIdx]?.focus();
    }
  };

  useEffect(() => {
    if (highlightedLine && textareaRef.current) {
      const lineHeight = 21;
      textareaRef.current.scrollTop = Math.max(0, (highlightedLine - 3) * lineHeight);
      if (gutterRef.current) {
        gutterRef.current.scrollTop = textareaRef.current.scrollTop;
      }
    }
  }, [highlightedLine]);

  return (
    <div className="flex flex-col h-full bg-[#0E1015] border border-[#1E222D] rounded-[8px] overflow-hidden shadow-tactile">
      {/* MULTI-FILE TAB BAR */}
      <div className="flex items-center justify-between border-b border-[#1E222D] bg-[#08090C] px-2 pt-1.5 overflow-x-auto scrollbar-none">
        <div
          className="flex items-center gap-1"
          role="tablist"
          aria-label="Workspace files"
        >
          {fileList.map((file, idx) => {
            const normFile = normalizePath(file);
            const isActive = normFile === normActive;
            const isConfig = normFile === 'archon.config.json';
            const fileDiags = diagnostics.filter(
              (d) => normalizePath(d.file) === normFile
            );
            const isDirty = fileDiags.length > 0;

            return (
              <div
                key={file}
                ref={(el) => {
                  tabRefs.current[idx] = el;
                }}
                role="tab"
                tabIndex={isActive ? 0 : -1}
                aria-selected={isActive}
                onClick={() => onSelectFile(file)}
                onKeyDown={(e) => handleTabKeyDown(e, idx)}
                className={`group flex items-center gap-2 px-3 py-1.5 rounded-t-[6px] border-t border-x cursor-pointer text-xs font-mono transition-all duration-150 select-none focus:outline-none focus-visible:ring-1 focus-visible:ring-[#FF6B35] ${
                  isActive
                    ? 'bg-[#0E1015] border-[#2D3445] text-[#F1F5F9] font-medium shadow-sm'
                    : 'bg-transparent border-transparent text-[#94A3B8] hover:text-[#F1F5F9] hover:bg-[#151821]/50'
                }`}
              >
                {isConfig ? (
                  <Settings
                    className={`w-3.5 h-3.5 ${isActive ? 'text-[#FF6B35]' : 'text-[#64748B]'}`}
                  />
                ) : (
                  <FileCode
                    className={`w-3.5 h-3.5 ${isActive ? 'text-[#38BDF8]' : 'text-[#64748B]'}`}
                  />
                )}

                <span className="truncate max-w-[140px]">{file}</span>

                {isDirty && (
                  <span
                    className="w-1.5 h-1.5 rounded-full bg-[#FF4D4D] animate-pulse"
                    title={`${fileDiags.length} violation(s)`}
                  />
                )}

                {!isConfig && fileList.length > 1 && (
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onRemoveFile(file);
                    }}
                    className="opacity-0 group-hover:opacity-100 focus:opacity-100 hover:text-[#FF4D4D] transition-opacity ml-1 p-0.5 rounded cursor-pointer"
                    title="Delete file"
                    aria-label={`Delete ${file}`}
                  >
                    <X className="w-3 h-3" />
                  </button>
                )}
              </div>
            );
          })}

          {/* ADD FILE BUTTON */}
          {newFileInputOpen ? (
            <div className="flex items-center gap-1 pl-1">
              <input
                type="text"
                autoFocus
                placeholder="domain/order.ts"
                value={newFileName}
                onChange={(e) => setNewFileName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') handleCreateFile();
                  if (e.key === 'Escape') setNewFileInputOpen(false);
                }}
                className="bg-[#151821] border border-[#2D3445] text-[#F1F5F9] text-xs font-mono px-2 py-0.5 rounded focus:outline-none focus:border-[#FF6B35] w-36"
              />
              <button
                type="button"
                onClick={handleCreateFile}
                className="p-1 text-[#00E599] hover:bg-[#151821] rounded cursor-pointer"
                title="Save file"
                aria-label="Save new file"
              >
                <Check className="w-3 h-3" />
              </button>
              <button
                type="button"
                onClick={() => setNewFileInputOpen(false)}
                className="p-1 text-[#64748B] hover:text-[#FF4D4D] rounded cursor-pointer"
                title="Cancel"
                aria-label="Cancel new file"
              >
                <X className="w-3 h-3" />
              </button>
            </div>
          ) : (
            <button
              type="button"
              onClick={() => setNewFileInputOpen(true)}
              className="p-1.5 text-[#64748B] hover:text-[#F1F5F9] hover:bg-[#151821] rounded-[4px] transition-colors cursor-pointer"
              title="Add new file"
              aria-label="Add new file"
            >
              <Plus className="w-3.5 h-3.5" />
            </button>
          )}
        </div>

        {/* COPY CONTENT BUTTON */}
        <div className="flex items-center gap-2 pb-1.5">
          <button
            type="button"
            onClick={handleCopy}
            className="flex items-center gap-1 px-2 py-1 text-[11px] font-mono text-[#94A3B8] hover:text-[#F1F5F9] bg-[#151821] border border-[#1E222D] rounded-[4px] transition-colors cursor-pointer"
            aria-label="Copy file content"
          >
            {copied ? (
              <>
                <Check className="w-3 h-3 text-[#00E599]" />
                <span className="text-[#00E599]">COPIED</span>
              </>
            ) : (
              <>
                <Copy className="w-3 h-3" />
                <span>COPY</span>
              </>
            )}
          </button>
        </div>
      </div>

      {/* EDITOR HUD HEADER */}
      <div className="flex items-center justify-between px-3 py-1.5 bg-[#060709] border-b border-[#1E222D] text-xs font-mono text-[#94A3B8]">
        <div className="flex items-center gap-2">
          <span className="text-[#F1F5F9] font-medium">{activeFile}</span>
          <span>•</span>
          <span>{lines.length} lines</span>
        </div>

        <div className="flex items-center gap-2">
          {hasViolations ? (
            <TelemetryBadge
              status="error"
              size="xs"
              label={`${activeFileDiagnostics.length} VIOLATION${activeFileDiagnostics.length > 1 ? 'S' : ''}`}
            />
          ) : (
            <TelemetryBadge status="success" size="xs" dot label="CLEAN" />
          )}
          <span className="text-[11px] text-[#64748B]">UTF-8</span>
        </div>
      </div>

      {/* CODE VIEWPORT & GUTTER */}
      <div className="relative flex-1 flex overflow-hidden bg-[#060709]">
        <div
          ref={gutterRef}
          aria-hidden="true"
          className="w-12 select-none border-r border-[#1E222D] bg-[#060709] text-[#64748B] font-mono text-[12px] leading-[21px] py-3 text-right pr-2 overflow-hidden flex flex-col"
        >
          {lines.map((_, idx) => {
            const lineNum = idx + 1;
            const lineDiags = violatingLinesMap.get(lineNum);
            const isViolating = Boolean(lineDiags && lineDiags.length > 0);
            const isHighlighted = highlightedLine === lineNum;

            return (
              <div
                key={lineNum}
                className={`h-[21px] flex items-center justify-end gap-1 ${
                  isHighlighted
                    ? 'text-[#FF6B35] font-bold bg-[#FF6B35]/10'
                    : isViolating
                    ? 'text-[#FF4D4D] font-bold bg-[#FF4D4D]/15'
                    : 'text-[#64748B]'
                }`}
              >
                {isViolating && (
                  <AlertTriangle className="w-2.5 h-2.5 text-[#FF4D4D] inline" />
                )}
                <span>{lineNum}</span>
              </div>
            );
          })}
        </div>

        <textarea
          ref={textareaRef}
          value={currentContent}
          onChange={(e) => onChangeContent(activeFile, e.target.value)}
          onScroll={handleScroll}
          spellCheck={false}
          autoCapitalize="off"
          autoComplete="off"
          autoCorrect="off"
          className="flex-1 w-full bg-transparent text-[#F1F5F9] font-mono text-[12px] leading-[21px] p-3 resize-none focus:outline-none overflow-auto whitespace-pre selection:bg-[#FF6B35]/30 selection:text-white"
          style={{
            fontFamily: 'JetBrains Mono, Menlo, monospace',
            tabSize: 2,
          }}
          aria-label={`Code editor for ${activeFile}`}
        />
      </div>

      {/* INLINE DIAGNOSTIC BANNER (FOR ACTIVE FILE) */}
      {hasViolations && (
        <div className="border-t border-[#FF4D4D]/30 bg-[#FF4D4D]/10 px-3 py-2 flex items-center justify-between text-xs font-mono">
          <div className="flex items-center gap-2 text-[#FF4D4D]">
            <AlertTriangle className="w-4 h-4 shrink-0" />
            <span className="font-semibold">
              {activeFileDiagnostics[0].ruleName} (Line {activeFileDiagnostics[0].line})
            </span>
            <span className="text-[#F1F5F9] truncate max-w-md">
              {activeFileDiagnostics[0].message}
            </span>
          </div>
          <span className="text-[11px] text-[#FF4D4D] uppercase tracking-wider shrink-0">
            {activeFileDiagnostics.length} issue{activeFileDiagnostics.length > 1 ? 's' : ''} in file
          </span>
        </div>
      )}
    </div>
  );
};
