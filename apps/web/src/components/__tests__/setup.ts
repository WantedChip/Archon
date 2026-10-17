import '@testing-library/jest-dom/vitest';
import { vi } from 'vitest';

// Global DOM mocks for JSDOM
if (typeof window !== 'undefined') {
  Object.defineProperty(window, 'scrollTo', { value: vi.fn(), writable: true });
  window.HTMLElement.prototype.scrollIntoView = vi.fn();
}
