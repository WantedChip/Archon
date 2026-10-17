import { getCycleA } from './cycle_a';

export function getCycleB(): string {
  return `B:${getCycleA()}`;
}
