import { getCycleB } from './cycle_b';

export function getCycleA(): string {
  return `A:${getCycleB()}`;
}
