import React from 'react';

export interface CommandHeaderProps {
  eyebrow?: string;
  title: string;
  description?: string;
  telemetry?: React.ReactNode;
  actions?: React.ReactNode;
  as?: 'h1' | 'h2' | 'h3';
  className?: string;
}

export const CommandHeader: React.FC<CommandHeaderProps> = ({
  eyebrow,
  title,
  description,
  telemetry,
  actions,
  as = 'h2',
  className = '',
}) => {
  const HeadingTag = as;
  const headingSize =
    as === 'h1'
      ? 'text-2xl md:text-3xl'
      : as === 'h2'
        ? 'text-xl md:text-2xl'
        : 'text-lg md:text-xl';

  return (
    <div
      className={`flex flex-col md:flex-row md:items-end justify-between gap-4 pb-4 border-b border-[#1E222D] ${className}`}
      data-component="command-header"
    >
      <div className="space-y-1">
        {eyebrow && (
          <div className="flex flex-wrap items-center gap-2">
            <span className="font-mono text-[11px] font-semibold uppercase tracking-[0.08em] text-[#FF6B35]">
              {eyebrow}
            </span>
            {telemetry && <div className="inline-flex items-center">{telemetry}</div>}
          </div>
        )}
        <HeadingTag className={`font-display ${headingSize} font-bold tracking-tight text-[#F1F5F9]`}>
          {title}
        </HeadingTag>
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
