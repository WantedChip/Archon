import React from 'react';

export interface CommandHeaderProps {
  eyebrow?: string;
  title: string;
  description?: string;
  telemetry?: React.ReactNode;
  actions?: React.ReactNode;
  className?: string;
}

export const CommandHeader: React.FC<CommandHeaderProps> = ({
  eyebrow,
  title,
  description,
  telemetry,
  actions,
  className = '',
}) => {
  return (
    <div
      className={`flex flex-col md:flex-row md:items-end justify-between gap-4 pb-4 border-b border-[#1E222D] ${className}`}
      data-component="command-header"
    >
      <div className="space-y-1">
        {eyebrow && (
          <div className="flex items-center gap-2">
            <span className="font-mono text-[11px] font-semibold uppercase tracking-[0.08em] text-[#FF6B35]">
              {eyebrow}
            </span>
            {telemetry && <div className="inline-flex items-center">{telemetry}</div>}
          </div>
        )}
        <h1 className="font-display text-2xl md:text-3xl font-bold tracking-tight text-[#F1F5F9]">
          {title}
        </h1>
        {description && (
          <p className="font-sans text-sm text-[#94A3B8] max-w-2xl leading-relaxed">
            {description}
          </p>
        )}
      </div>
      {actions && <div className="flex items-center gap-2 shrink-0">{actions}</div>}
    </div>
  );
};
