import type { Config } from 'tailwindcss';

const config: Config = {
  content: [
    './index.html',
    './src/**/*.{js,ts,jsx,tsx}',
  ],
  darkMode: 'class',
  theme: {
    extend: {
      colors: {
        surface: {
          base: 'var(--surface-base, #08090C)',
          card: 'var(--surface-card, #0E1015)',
          elevated: 'var(--surface-elevated, #151821)',
          overlay: 'var(--surface-overlay, #1C202C)',
          terminal: 'var(--surface-terminal, #060709)',
        },
        border: {
          subtle: 'var(--border-subtle, #1E222D)',
          medium: 'var(--border-medium, #2D3445)',
          strong: 'var(--border-strong, #2E3446)',
          focus: 'var(--border-focus, #4B556D)',
        },
        accent: {
          ember: 'var(--accent-ember, #FF6B35)',
          'ember-hover': 'var(--accent-ember-hover, #FF8252)',
          emerald: 'var(--status-success, #00E599)',
          crimson: 'var(--status-error, #FF4D4D)',
          cyan: 'var(--status-info, #38BDF8)',
        },
        status: {
          success: 'var(--status-success, #00E599)',
          error: 'var(--status-error, #FF4D4D)',
          warning: 'var(--status-warning, #FBBF24)',
          info: 'var(--status-info, #38BDF8)',
        },
        obsidian: {
          text: {
            primary: 'var(--text-primary, #F1F5F9)',
            secondary: 'var(--text-secondary, #94A3B8)',
            muted: 'var(--text-muted, #64748B)',
          },
        },
      },
      fontFamily: {
        display: ['"Space Grotesk"', 'ui-sans-serif', 'system-ui', '-apple-system', 'BlinkMacSystemFont', '"Segoe UI"', 'sans-serif'],
        sans: ['ui-sans-serif', 'system-ui', '-apple-system', 'BlinkMacSystemFont', '"Segoe UI"', 'Roboto', 'sans-serif'],
        mono: ['"JetBrains Mono"', 'ui-monospace', 'SFMono-Regular', 'Menlo', 'Monaco', 'Consolas', '"Liberation Mono"', '"Courier New"', 'monospace'],
      },
      borderRadius: {
        sm: '3px',
        md: '6px',
        lg: '8px',
        xl: '12px',
      },
      boxShadow: {
        tactile: 'inset 0 1px 0 0 rgba(255, 255, 255, 0.07)',
        terminal: 'inset 0 0 0 1px rgba(255, 255, 255, 0.05), 0 12px 32px -8px rgba(0, 0, 0, 0.8)',
        'ember-glow': '0 0 24px rgba(255, 107, 53, 0.15)',
        'emerald-glow': '0 0 16px rgba(0, 229, 153, 0.2)',
      },
      letterSpacing: {
        eyebrow: '0.08em',
      },
    },
  },
  plugins: [],
};

export default config;
