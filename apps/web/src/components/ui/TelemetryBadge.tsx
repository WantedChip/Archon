import React from 'react';

export type TelemetryStatus = 'success' | 'error' | 'warning' | 'info' | 'neutral';
export type BadgeSize = 'xs' | 'sm' | 'md';

export interface TelemetryBadgeProps extends React.HTMLAttributes<HTMLSpanElement> {
  status?: TelemetryStatus;
  size?: BadgeSize;
  dot?: boolean;
  pulse?: boolean;
  label?: string;
  children?: React.ReactNode;
}

export const TelemetryBadge: React.FC<TelemetryBadgeProps> = ({
  status = 'neutral',
  size = 'sm',
  dot = false,
  pulse = false,
  label,
  children,
  className = '',
  ...props
}) => {
  const statusStyles: Record<TelemetryStatus, { container: string; dot: string; text: string }> = {
    success: {
      container: 'bg-[#00E599]/10 border-[#00E599]/30 text-[#00E599]',
      dot: 'bg-[#00E599]',
      text: 'text-[#00E599]',
    },
    error: {
      container: 'bg-[#FF4D4D]/10 border-[#FF4D4D]/30 text-[#FF4D4D]',
      dot: 'bg-[#FF4D4D]',
      text: 'text-[#FF4D4D]',
    },
    warning: {
      container: 'bg-[#FBBF24]/10 border-[#FBBF24]/30 text-[#FBBF24]',
      dot: 'bg-[#FBBF24]',
      text: 'text-[#FBBF24]',
    },
    info: {
      container: 'bg-[#38BDF8]/10 border-[#38BDF8]/30 text-[#38BDF8]',
      dot: 'bg-[#38BDF8]',
      text: 'text-[#38BDF8]',
    },
    neutral: {
      container: 'bg-[#151821] border-[#1E222D] text-[#94A3B8]',
      dot: 'bg-[#94A3B8]',
      text: 'text-[#94A3B8]',
    },
  };

  const sizeStyles: Record<BadgeSize, string> = {
    xs: 'text-[10px] px-1.5 py-0.5 gap-1 tracking-wider',
    sm: 'text-xs px-2 py-0.5 gap-1.5 tracking-normal',
    md: 'text-xs md:text-sm px-2.5 py-1 gap-2 tracking-normal',
  };

  const current = statusStyles[status];

  return (
    <span
      className={`inline-flex items-center font-mono font-medium rounded-[3px] border tabular-nums select-none ${current.container} ${sizeStyles[size]} ${className}`}
      data-component="telemetry-badge"
      data-status={status}
      {...props}
    >
      {dot && (
        <span className="relative flex h-2 w-2 items-center justify-center">
          {pulse && (
            <span
              className={`absolute inline-flex h-full w-full rounded-full opacity-75 animate-ping ${current.dot}`}
            />
          )}
          <span className={`relative inline-flex h-1.5 w-1.5 rounded-full ${current.dot}`} />
        </span>
      )}
      <span>{label || children}</span>
    </span>
  );
};
