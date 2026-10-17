import React, { forwardRef } from 'react';

export type CardPadding = 'none' | 'sm' | 'md' | 'lg';

export interface HairlineCardProps extends React.HTMLAttributes<HTMLDivElement> {
  interactive?: boolean;
  padding?: CardPadding;
  glow?: 'none' | 'ember' | 'emerald';
  as?: React.ElementType;
}

export const HairlineCard = forwardRef<HTMLDivElement, HairlineCardProps>(
  (
    {
      children,
      interactive = false,
      padding = 'md',
      glow = 'none',
      as: Component = 'div',
      className = '',
      ...props
    },
    ref
  ) => {
    const paddingStyles: Record<CardPadding, string> = {
      none: 'p-0',
      sm: 'p-4',
      md: 'p-6',
      lg: 'p-8',
    };

    const glowStyles = {
      none: '',
      ember: 'hover:shadow-ember-glow border-[#FF6B35]/30',
      emerald: 'hover:shadow-emerald-glow border-[#00E599]/30',
    };

    const interactiveStyles = interactive
      ? 'hover:bg-[#151821] hover:border-[#2D3445] transition-all duration-100 ease-out cursor-pointer active:translate-y-[0.5px]'
      : '';

    return (
      <Component
        ref={ref}
        className={`bg-[#0E1015] border border-[#1E222D] rounded-[8px] shadow-tactile text-[#F1F5F9] ${paddingStyles[padding]} ${interactiveStyles} ${glowStyles[glow]} ${className}`}
        data-component="hairline-card"
        {...props}
      >
        {children}
      </Component>
    );
  }
);

HairlineCard.displayName = 'HairlineCard';
