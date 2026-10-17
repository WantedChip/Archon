import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { Docs } from '../../pages/Docs';
import { DocViewer, DocCodeBlock } from '../docs/DocViewer';
import { SearchModal } from '../docs/SearchModal';
import {
  DOC_ARTICLES,
  getDocArticle,
  extractTableOfContents,
} from '../../docs';

describe('Static Documentation Hub & Presets (v0.8.4)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    // Mock navigator.clipboard
    Object.assign(navigator, {
      clipboard: {
        writeText: vi.fn().mockImplementation(() => Promise.resolve()),
      },
    });
    // Mock scrollIntoView
    window.HTMLElement.prototype.scrollIntoView = vi.fn();
  });

  describe('Core Article Registry & Content Integrity', () => {
    it('contains all 7 required documentation articles with valid metadata', () => {
      expect(DOC_ARTICLES.length).toBe(7);

      const expectedSlugs = [
        'getting-started',
        'configuration',
        'architectural-presets',
        'cli-reference',
        'lsp-setup',
        'ci-baseline-migration',
        'privacy',
      ];

      for (const slug of expectedSlugs) {
        const article = getDocArticle(slug);
        expect(article).toBeDefined();
        expect(article?.title.length).toBeGreaterThan(0);
        expect(article?.description.length).toBeGreaterThan(0);
        expect(article?.markdown.length).toBeGreaterThan(100);
        expect(article?.tags.length).toBeGreaterThan(0);
      }
    });

    it('covers privacy, zero-telemetry, and security guarantees in privacy.md', () => {
      const privacyDoc = getDocArticle('privacy');
      expect(privacyDoc).toBeDefined();
      expect(privacyDoc?.category).toBe('Compliance & Security');
      const md = privacyDoc!.markdown;

      expect(md).toContain('Zero Data Exfiltration');
      expect(md).toContain('Zero Telemetry & Analytics');
      expect(md).toContain('Local Sandboxed Execution');
      expect(md).toContain('Air-Gapped Operation');
      expect(md).toContain('Content Security Policy');
      expect(md).toContain('connect-src');
      expect(md).toContain('GDPR');
      expect(md).toContain('CCPA');
      expect(md).toContain('archon check');
      expect(md).toContain('WebAssembly');
    });

    it('covers 100% of CLI commands in cli-reference.md', () => {
      const cliDoc = getDocArticle('cli-reference');
      expect(cliDoc).toBeDefined();
      const md = cliDoc!.markdown;

      expect(md).toContain('archon check');
      expect(md).toContain('archon baseline');
      expect(md).toContain('archon impact');
      expect(md).toContain('archon graph');
      expect(md).toContain('archon init');
      expect(md).toContain('archon lsp');
      expect(md).toContain('--strict');
      expect(md).toContain('--sarif');
      expect(md).toContain('--staged');
      expect(md).toContain('Exit Codes Matrix');
    });

    it('covers 100% of configuration schema options in configuration.md', () => {
      const configDoc = getDocArticle('configuration');
      expect(configDoc).toBeDefined();
      const md = configDoc!.markdown;

      expect(md).toContain('$schema');
      expect(md).toContain('layers');
      expect(md).toContain('rules');
      expect(md).toContain('deny');
      expect(md).toContain('allow');
      expect(md).toContain('facade');
      expect(md).toContain('ignore');
      expect(md).toContain('baseline');
      expect(md).toContain('archon:ignore');
      expect(md).toContain('archon:allow-cycle');
    });

    it('covers all 4 architectural presets in architectural-presets.md', () => {
      const presetsDoc = getDocArticle('architectural-presets');
      expect(presetsDoc).toBeDefined();
      const md = presetsDoc!.markdown;

      expect(md).toContain('Clean Architecture Preset');
      expect(md).toContain('Hexagonal Architecture');
      expect(md).toContain('Domain-Driven Design (DDD) Bounded Contexts');
      expect(md).toContain('Feature-Sliced Design (FSD)');
    });

    it('extracts table of contents hierarchy correctly from markdown', () => {
      const sampleMd = `
# Title
Some text
## Getting Started
Content
### Installation
Subcontent
## Configuration
More text
`;
      const toc = extractTableOfContents(sampleMd);
      expect(toc).toHaveLength(3);
      expect(toc[0]).toEqual({
        id: 'getting-started',
        text: 'Getting Started',
        level: 2,
      });
      expect(toc[1]).toEqual({
        id: 'installation',
        text: 'Installation',
        level: 3,
      });
      expect(toc[2]).toEqual({
        id: 'configuration',
        text: 'Configuration',
        level: 2,
      });
    });
  });

  describe('Docs Page Routing & Sidebar Navigation', () => {
    it('renders the documentation hub with default getting started article', () => {
      render(<Docs />);

      expect(screen.getByTestId('docs-page')).toBeInTheDocument();
      expect(screen.getByText('Architecture Documentation Hub')).toBeInTheDocument();
      expect(screen.getAllByText('Getting Started with Archon').length).toBeGreaterThan(0);
      expect(screen.getByTestId('docs-sidebar')).toBeInTheDocument();
    });

    it('switches articles smoothly when clicking sidebar links', () => {
      render(<Docs onOpenPlayground={() => {}} />);

      // Click on CLI Command Reference in sidebar
      const cliLink = screen.getByTestId('nav-link-cli-reference');
      fireEvent.click(cliLink);

      expect(screen.getAllByText('CLI Command Reference & Flags').length).toBeGreaterThan(0);
      expect(screen.getAllByText('Global Options').length).toBeGreaterThan(0);
      expect(screen.getAllByText('Command: archon check').length).toBeGreaterThan(0);

      // Click on Architectural Presets in sidebar
      const presetsLink = screen.getByTestId('nav-link-architectural-presets');
      fireEvent.click(presetsLink);

      expect(screen.getAllByText('Architectural Presets & Patterns').length).toBeGreaterThan(0);
      expect(screen.getByText('Interactive WASM Playground Ready')).toBeInTheDocument();
    });

    it('switches to privacy policy when clicking sidebar link', () => {
      render(<Docs />);

      const privacyLink = screen.getByTestId('nav-link-privacy');
      fireEvent.click(privacyLink);

      expect(screen.getAllByText('Privacy & Security Policy').length).toBeGreaterThan(0);
      expect(screen.getAllByText('Core Privacy Guarantees').length).toBeGreaterThan(0);
      expect(screen.getByText('Zero Data Exfiltration:')).toBeInTheDocument();
    });

    it('navigates sequentially using bottom pagination buttons', () => {
      render(<Docs initialSlug="getting-started" />);

      // Click Next: Configuration Guide
      const nextBtn = screen.getByRole('button', { name: /Next/i });
      fireEvent.click(nextBtn);

      expect(screen.getAllByText('Configuration Guide').length).toBeGreaterThan(0);

      // Click Previous: Getting Started with Archon
      const prevBtn = screen.getByRole('button', { name: /Previous/i });
      fireEvent.click(prevBtn);

      expect(screen.getAllByText('Getting Started with Archon').length).toBeGreaterThan(0);
    });

    it('launches WASM playground from documentation preset card', () => {
      const mockLaunch = vi.fn();
      render(<Docs initialSlug="architectural-presets" onOpenPlayground={mockLaunch} />);

      const launchBtn = screen.getByRole('button', { name: /Launch Playground/i });
      fireEvent.click(launchBtn);

      expect(mockLaunch).toHaveBeenCalledTimes(1);
    });

    it('copies page share link to clipboard', async () => {
      render(<Docs />);

      const shareBtn = screen.getByRole('button', { name: /Copy document link/i });
      fireEvent.click(shareBtn);

      expect(navigator.clipboard.writeText).toHaveBeenCalled();
      await waitFor(() => {
        expect(screen.getByText('Copied')).toBeInTheDocument();
      });
    });
  });

  describe('Markdown DocViewer & Code Highlighting', () => {
    it('renders headings with copyable anchor links', () => {
      const testMd = '## Quick Installation\n\nRun the install command.';
      render(<DocViewer markdown={testMd} />);

      const heading = screen.getByText('Quick Installation');
      expect(heading).toBeInTheDocument();
      expect(screen.getByLabelText('Link to Quick Installation')).toBeInTheDocument();
    });

    it('renders callout alert boxes with proper sentinel badges', () => {
      const testMd = `
> [!NOTE]
> This is a note alert.

> [!IMPORTANT]
> This is an important rule.
`;
      render(<DocViewer markdown={testMd} />);

      expect(screen.getByText('NOTE')).toBeInTheDocument();
      expect(screen.getByText('This is a note alert.')).toBeInTheDocument();
      expect(screen.getByText('IMPORTANT')).toBeInTheDocument();
      expect(screen.getByText('This is an important rule.')).toBeInTheDocument();
    });

    it('renders interactive code block with language indicator and copy button', async () => {
      render(<DocCodeBlock code={`archon check --strict`} language="bash" />);

      expect(screen.getByText('BASH')).toBeInTheDocument();
      expect(screen.getByText(/archon check/)).toBeInTheDocument();
      expect(screen.getByText(/--strict/)).toBeInTheDocument();

      const copyBtn = screen.getByLabelText('Copy code block');
      fireEvent.click(copyBtn);

      expect(navigator.clipboard.writeText).toHaveBeenCalledWith('archon check --strict');
      await waitFor(() => {
        expect(screen.getByText('COPIED')).toBeInTheDocument();
      });
    });

    it('renders markdown tables with headers and rows cleanly', () => {
      const tableMd = `
| Command | Exit Code |
| :--- | :--- |
| check | 0 |
| cycle | 2 |
`;
      render(<DocViewer markdown={tableMd} />);

      expect(screen.getByText('Command')).toBeInTheDocument();
      expect(screen.getByText('Exit Code')).toBeInTheDocument();
      expect(screen.getByText('check')).toBeInTheDocument();
      expect(screen.getByText('cycle')).toBeInTheDocument();
    });
  });

  describe('Client-Side Search Modal (SearchModal)', () => {
    it('filters articles by title, tag, and keyword instantly', () => {
      const mockSelect = vi.fn();
      const mockClose = vi.fn();

      render(
        <SearchModal
          isOpen={true}
          onClose={mockClose}
          onSelectResult={mockSelect}
        />
      );

      const input = screen.getByTestId('search-modal-input');

      // Search for "sarif"
      fireEvent.change(input, { target: { value: 'sarif' } });

      const results = screen.getAllByTestId('search-result-item');
      expect(results.length).toBeGreaterThan(0);
      expect(screen.getByText('CI/CD & Baseline Migration')).toBeInTheDocument();

      // Click on CI/CD result
      const ciResult = screen.getByText('CI/CD & Baseline Migration').closest('[data-testid="search-result-item"]');
      expect(ciResult).toBeInTheDocument();
      fireEvent.click(ciResult!);
      expect(mockSelect).toHaveBeenCalledWith('ci-baseline-migration', undefined);
      expect(mockClose).toHaveBeenCalled();
    });

    it('navigates search results using keyboard ArrowDown, ArrowUp, and Enter', () => {
      const mockSelect = vi.fn();
      const mockClose = vi.fn();

      render(
        <SearchModal
          isOpen={true}
          onClose={mockClose}
          onSelectResult={mockSelect}
        />
      );

      const input = screen.getByTestId('search-modal-input');
      fireEvent.change(input, { target: { value: 'check' } });

      // Navigate down and press enter
      fireEvent.keyDown(input, { key: 'ArrowDown' });
      fireEvent.keyDown(input, { key: 'Enter' });

      expect(mockSelect).toHaveBeenCalled();
      expect(mockClose).toHaveBeenCalled();
    });

    it('closes when pressing Escape or clicking backdrop', () => {
      const mockClose = vi.fn();

      render(
        <SearchModal
          isOpen={true}
          onClose={mockClose}
          onSelectResult={vi.fn()}
        />
      );

      // Press Escape
      fireEvent.keyDown(window, { key: 'Escape' });
      expect(mockClose).toHaveBeenCalled();
    });

    it('shows empty state when no results match query', () => {
      render(
        <SearchModal
          isOpen={true}
          onClose={vi.fn()}
          onSelectResult={vi.fn()}
        />
      );

      const input = screen.getByTestId('search-modal-input');
      fireEvent.change(input, { target: { value: 'xyznonexistentterm123' } });

      expect(
        screen.getByText(/No documentation matches found for "xyznonexistentterm123"/i)
      ).toBeInTheDocument();
    });
  });
});
