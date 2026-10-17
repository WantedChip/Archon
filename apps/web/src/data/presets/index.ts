import { Preset, PresetKey } from './types';
import { cleanArchitecturePreset } from './cleanArchitecture';
import { hexagonalPreset } from './hexagonal';
import { dddPreset } from './ddd';
import { cycleTrapPreset } from './cycleTrap';

export * from './types';
export { cleanArchitecturePreset } from './cleanArchitecture';
export { hexagonalPreset } from './hexagonal';
export { dddPreset } from './ddd';
export { cycleTrapPreset } from './cycleTrap';

export const presets: Record<PresetKey, Preset> = {
  cleanArchitecture: cleanArchitecturePreset,
  hexagonal: hexagonalPreset,
  ddd: dddPreset,
  cycleTrap: cycleTrapPreset,
};

export const presetsList: Preset[] = [
  cleanArchitecturePreset,
  hexagonalPreset,
  dddPreset,
  cycleTrapPreset,
];

export function getPreset(keyOrId: string): Preset {
  if (keyOrId in presets) {
    return presets[keyOrId as PresetKey];
  }
  const found = presetsList.find((p) => p.id === keyOrId);
  return found || cleanArchitecturePreset;
}
