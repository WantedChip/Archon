import React, { forwardRef } from 'react';

export type ButtonVariant = 'primary' | 'secondary' | 'danger' | 'ghost' | 'outline';
export type ButtonSize = 'sm' | 'md' | 'lg';

export interface TacticalButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  icon?: React.ReactNode;
  iconPosition?: 'left' | 'right';
  isLoading?: boolean;
}

export const TacticalButton = forwardRef<HTMLButtonElement, TacticalButtonProps>(
  (
    {
      children,
      variant = 'primary',
      size = 'md',
      icon,
      iconPosition = 'left',
      isLoading = false,
      disabled,
      className = '',
      ...props
    },
    ref
  ) => {
    const baseStyles =
      'inline-flex items-center justify-center font-medium transition-all duration-100 ease-out select-none focus:outline-none focus-visible:ring-2 focus-visible:ring-offset-1 focus-visible:ring-offset-[#08090C] rounded-[6px] tracking-tight disabled:opacity-40 disabled:pointer-events-none cursor-pointer';

    const variantStyles: Record<ButtonVariant, string> = {
      primary:
        'bg-[#FF6B35] hover:bg-[#FF8252] text-[#08090C] font-semibold border border-[#FF8252]/40 shadow-tactile focus-visible:ring-[#FF6B35] active:translate-y-[0.5px]',
      secondary:
        'bg-[#151821] hover:bg-[#1C202C] text-[#F1F5F9] border border-[#2D3445] hover:border-[#4B556D] shadow-tactile focus-visible:ring-[#4B556D] active:translate-y-[0.5px]',
      danger:
        'bg-[#FF4D4D]/15 hover:bg-[#FF4D4D]/25 text-[#FF4D4D] border border-[#FF4D4D]/40 hover:border-[#FF4D4D]/70 focus-visible:ring-[#FF4D4D] active:translate-y-[0.5px]',
      ghost:
        'bg-transparent hover:bg-[#151821] text-[#94A3B8] hover:text-[#F1F5F9] border border-transparent focus-visible:ring-[#2D3445]',
      outline:
        'bg-transparent hover:bg-[#151821] text-[#F1F5F9] border border-[#1E222D] hover:border-[#2D3445] shadow-tactile focus-visible:ring-[#4B556D]',
    };

    const sizeStyles: Record<ButtonSize, string> = {
      sm: 'text-xs px-2.5 py-1 gap-1.5 font-mono',
      md: 'text-xs md:text-sm px-3.5 py-1.5 gap-2',
      lg: 'text-sm md:text-base px-5 py-2.5 gap-2.5',
    };

    return (
      <button
        ref={ref}
        disabled={disabled || isLoading}
        className={`${baseStyles} ${variantStyles[variant]} ${sizeStyles[size]} ${className}`}
        data-component="tactical-button"
        {...props}
      >
        {isLoading ? (
          <span className="inline-block w-3.5 h-3.5 border-2 border-current border-t-transparent rounded-full animate-spin mr-1" />
        ) : (
          icon && iconPosition === 'left' && <span className="inline-flex shrink-0">{icon}</span>
        )}
        <span>{children}</span>
        {!isLoading && icon && iconPosition === 'right' && (
          <span className="inline-flex shrink-0">{icon}</span>
        )}
      </button>
    );
  }
);

TacticalButton.displayName = 'TacticalButton';
