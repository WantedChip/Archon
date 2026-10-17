export interface Preset {
  id: string;
  name: string;
  description: string;
  tag: string;
  files: Record<string, string>;
  defaultActiveFile: string;
}

export type PresetKey = 'cleanArchitecture' | 'hexagonal' | 'ddd' | 'cycleTrap';
