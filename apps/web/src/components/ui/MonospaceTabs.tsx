import React, { useRef } from 'react';

export interface TabItem {
  id: string;
  label: string;
  count?: number | string;
  icon?: React.ReactNode;
}

export interface MonospaceTabsProps {
  tabs: TabItem[];
  activeTab: string;
  onChange: (tabId: string) => void;
  className?: string;
  variant?: 'underline' | 'pill';
}

export const MonospaceTabs: React.FC<MonospaceTabsProps> = ({
  tabs,
  activeTab,
  onChange,
  className = '',
  variant = 'underline',
}) => {
  const tabListRef = useRef<HTMLDivElement>(null);

  const handleKeyDown = (e: React.KeyboardEvent, index: number) => {
    let nextIndex: number | null = null;
    if (e.key === 'ArrowRight') {
      nextIndex = (index + 1) % tabs.length;
    } else if (e.key === 'ArrowLeft') {
      nextIndex = (index - 1 + tabs.length) % tabs.length;
    } else if (e.key === 'Home') {
      nextIndex = 0;
    } else if (e.key === 'End') {
      nextIndex = tabs.length - 1;
    }

    if (nextIndex !== null) {
      e.preventDefault();
      const nextTab = tabs[nextIndex];
      onChange(nextTab.id);
      const buttons = tabListRef.current?.querySelectorAll<HTMLButtonElement>('[role="tab"]');
      buttons?.[nextIndex]?.focus();
    }
  };

  return (
    <div
      ref={tabListRef}
      role="tablist"
      aria-orientation="horizontal"
      className={`inline-flex items-center gap-1 font-mono text-xs select-none ${
        variant === 'pill'
          ? 'bg-[#060709] p-1 border border-[#1E222D] rounded-[6px]'
          : 'border-b border-[#1E222D]'
      } ${className}`}
      data-component="monospace-tabs"
    >
      {tabs.map((tab, idx) => {
        const isActive = tab.id === activeTab;
        return (
          <button
            key={tab.id}
            role="tab"
            aria-selected={isActive}
            tabIndex={isActive ? 0 : -1}
            onClick={() => onChange(tab.id)}
            onKeyDown={(e) => handleKeyDown(e, idx)}
            className={`relative inline-flex items-center gap-2 px-3 py-1.5 transition-all duration-100 ease-out focus:outline-none focus-visible:ring-1 focus-visible:ring-[#FF6B35] cursor-pointer ${
              variant === 'pill'
                ? isActive
                  ? 'bg-[#151821] text-[#F1F5F9] font-semibold border border-[#2D3445] rounded-[4px] shadow-tactile'
                  : 'text-[#94A3B8] hover:text-[#F1F5F9] hover:bg-[#0E1015] rounded-[4px]'
                : isActive
                ? 'text-[#F1F5F9] font-semibold'
                : 'text-[#94A3B8] hover:text-[#F1F5F9]'
            }`}
          >
            {tab.icon && <span className="inline-flex shrink-0">{tab.icon}</span>}
            <span>{tab.label}</span>
            {tab.count !== undefined && (
              <span
                className={`tabular-nums text-[10px] px-1 py-0.2 rounded-[2px] ${
                  isActive
                    ? 'bg-[#FF6B35]/20 text-[#FF6B35]'
                    : 'bg-[#1E222D] text-[#64748B]'
                }`}
              >
                {tab.count}
              </span>
            )}
            {variant === 'underline' && isActive && (
              <span className="absolute bottom-0 left-0 right-0 h-[2px] bg-[#FF6B35]" />
            )}
          </button>
        );
      })}
    </div>
  );
};
