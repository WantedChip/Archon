import React from 'react';
import { Layers, RefreshCw, Repeat, Cpu } from 'lucide-react';
import { presetsList, Preset } from '../../data/presets';

export interface PresetSelectorProps {
  activePresetId: string;
  onSelectPreset: (presetId: string) => void;
  onResetWorkspace: () => void;
}

export const PresetSelector: React.FC<PresetSelectorProps> = ({
  activePresetId,
  onSelectPreset,
  onResetWorkspace,
}) => {
  const getPresetIcon = (id: string) => {
    switch (id) {
      case 'cleanArchitecture':
        return <Layers className="w-4 h-4 text-[#38BDF8]" />;
      case 'hexagonal':
        return <Cpu className="w-4 h-4 text-[#A855F7]" />;
      case 'ddd':
        return <Layers className="w-4 h-4 text-[#00E599]" />;
      case 'cycleTrap':
        return <Repeat className="w-4 h-4 text-[#FF4D4D]" />;
      default:
        return <Layers className="w-4 h-4 text-[#FF6B35]" />;
    }
  };

  return (
    <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3 bg-[#0E1015] border border-[#1E222D] p-2 rounded-[8px] font-mono text-xs shadow-tactile">
      <div className="flex items-center gap-1.5 overflow-x-auto scrollbar-none pb-1 sm:pb-0">
        <span className="text-[#64748B] text-[11px] uppercase tracking-wider px-2 shrink-0">
          PRESET:
        </span>
        {presetsList.map((preset: Preset) => {
          const isActive = preset.id === activePresetId;
          return (
            <button
              key={preset.id}
              onClick={() => onSelectPreset(preset.id)}
              className={`flex items-center gap-2 px-3 py-1.5 rounded-[6px] border transition-all duration-150 shrink-0 text-left cursor-pointer ${
                isActive
                  ? 'bg-[#151821] border-[#FF6B35] text-[#F1F5F9] shadow-sm'
                  : 'bg-[#08090C] border-[#1E222D] text-[#94A3B8] hover:text-[#F1F5F9] hover:border-[#2D3445]'
              }`}
            >
              {getPresetIcon(preset.id)}
              <div>
                <div className="font-semibold">{preset.name}</div>
                <div className="text-[10px] text-[#64748B]">{preset.tag}</div>
              </div>
            </button>
          );
        })}
      </div>

      <div className="flex items-center justify-end px-1">
        <button
          onClick={onResetWorkspace}
          className="flex items-center gap-1.5 px-3 py-1.5 text-xs text-[#94A3B8] hover:text-[#F1F5F9] bg-[#151821] hover:bg-[#1C202C] border border-[#1E222D] rounded-[6px] transition-colors cursor-pointer"
          title="Reset to preset default"
        >
          <RefreshCw className="w-3.5 h-3.5 text-[#FF6B35]" />
          <span>Reset Preset</span>
        </button>
      </div>
    </div>
  );
};
