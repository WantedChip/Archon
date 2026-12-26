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

describe('Static Documentation Hub & Presets (v1.0.0)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    Object.assign(navigator, {
      clipboard: {
        writeText: vi.fn().mockImplementation(() => Promise.resolve()),
      },
    });
    window.HTMLElement.prototype.scrollIntoView = vi.fn();
  });

  describe('Core Article Registry & Content Integrity', () => {
    it('contains all 8 documentation articles including installation with valid metadata', () => {
      expect(DOC_ARTICLES.length).toBe(8);

      const expectedSlugs = [
        'getting-started',
        'installation',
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

    it('covers privacy, zero-telemetry, and honest simulation posture in privacy.md', () => {
      const privacyDoc = getDocArticle('privacy');
      expect(privacyDoc).toBeDefined();
      expect(privacyDoc?.category).toBe('Compliance & Security');
      const md = privacyDoc!.markdown;

      expect(md).toContain('Zero Data Exfiltration');
      expect(md).toContain('Zero Telemetry & Analytics');
      expect(md).toContain('Client-Side TypeScript Simulation');
      expect(md).toContain('Air-Gapped Operation');
      expect(md).toContain('Content Security Policy');
      expect(md).toContain('connect-src');
      expect(md).toContain('.archon/cache/archon_cache.bin');
      expect(md).toContain('XXH3');
      expect(md).toContain('GDPR');
      expect(md).toContain('CCPA');
    });

    it('matches implemented CLI commands, flags, exit codes, and env vars in cli-reference.md', () => {
      const cliDoc = getDocArticle('cli-reference');
      expect(cliDoc).toBeDefined();
      const md = cliDoc!.markdown;

      expect(md).toContain('archon check');
      expect(md).toContain('archon baseline record');
      expect(md).toContain('archon baseline prune');
      expect(md).toContain('archon impact <SYMBOL>');
      expect(md).toContain('archon graph');
      expect(md).toContain('archon init');
      expect(md).toContain('archon cache clean');
      expect(md).toContain('archon lsp');
      expect(md).toContain('--strict');
      expect(md).toContain('--diff <REF>');
      expect(md).toContain('--github-annotations');
      expect(md).toContain('github-pr');
      expect(md).toContain('--staged');
      expect(md).toContain('NO_COLOR');
      expect(md).toContain('Exit Codes Matrix');
      expect(md).not.toContain('ARCHON_CACHE_DIR');
      expect(md).not.toContain('ARCHON_STRICT');
    });

    it('matches implemented ArchonConfig schema and pragmas in configuration.md', () => {
      const configDoc = getDocArticle('configuration');
      expect(configDoc).toBeDefined();
      const md = configDoc!.markdown;

      expect(md).toContain('patterns');
      expect(md).toContain('layers');
      expect(md).toContain('rules');
      expect(md).toContain('deny');
      expect(md).toContain('allow');
      expect(md).toContain('allowed_dependencies');
      expect(md).toContain('facade');
      expect(md).toContain('ignore');
      expect(md).toContain('baseline');
      expect(md).toContain('fail_on_untracked');
      expect(md).toContain('ignore_type_only');
      expect(md).toContain('archon-ignore-line');
      expect(md).toContain('archon-ignore-next-line');
      expect(md).toContain('archon-ignore-file');
      expect(md).not.toContain('archon:ignore');
      expect(md).not.toContain('archon:allow-cycle');
    });

    it('covers all 4 architectural presets in architectural-presets.md', () => {
      const presetsDoc = getDocArticle('architectural-presets');
      expect(presetsDoc).toBeDefined();
      const md = presetsDoc!.markdown;

      expect(md).toContain('Clean Architecture Preset');
      expect(md).toContain('Hexagonal Architecture');
      expect(md).toContain('Domain-Driven Design (DDD) Bounded Contexts');
      expect(md).toContain('Feature-Sliced Design (FSD)');
      expect(md).not.toContain('"match"');
    });

    it('extracts deduplicated table of contents hierarchy correctly from markdown', () => {
      const sampleMd = `
# Title
Some text
## Getting Started
Content
### Installation
Subcontent
## Getting Started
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
        id: 'getting-started-1',
        text: 'Getting Started',
        level: 2,
      });
    });
  });

  describe('Docs Page Routing & Sidebar Navigation', () => {
    it('renders the documentation hub with exactly one h1 and default getting started article', () => {
      render(<Docs />);

      expect(screen.getByTestId('docs-page')).toBeInTheDocument();
      expect(screen.getAllByRole('heading', { level: 1 })).toHaveLength(1);
      expect(screen.getByText('Architecture Documentation Hub')).toBeInTheDocument();
      expect(screen.getAllByText('Getting Started with Archon').length).toBeGreaterThan(0);
      expect(screen.getByTestId('docs-sidebar')).toBeInTheDocument();
    });

    it('switches articles smoothly when clicking sidebar links', () => {
      render(<Docs onOpenPlayground={() => {}} />);

      const cliLink = screen.getByTestId('nav-link-cli-reference');
      fireEvent.click(cliLink);

      expect(screen.getAllByText('CLI Command Reference & Flags').length).toBeGreaterThan(0);
      expect(screen.getAllByText(/Command: archon check/i).length).toBeGreaterThan(0);

      const presetsLink = screen.getByTestId('nav-link-architectural-presets');
      fireEvent.click(presetsLink);

      expect(screen.getAllByText('Architectural Presets & Patterns').length).toBeGreaterThan(0);
      expect(screen.getByText('Interactive Playground Ready')).toBeInTheDocument();
    });

    it('switches to installation guide and privacy policy when clicking sidebar links', () => {
      render(<Docs />);

      fireEvent.click(screen.getByTestId('nav-link-installation'));
      expect(screen.getAllByText('Installation Guide').length).toBeGreaterThan(0);

      fireEvent.click(screen.getByTestId('nav-link-privacy'));
      expect(screen.getAllByText('Privacy & Security Policy').length).toBeGreaterThan(0);
      expect(screen.getByText('Zero Data Exfiltration:')).toBeInTheDocument();
    });

    it('navigates sequentially using bottom pagination buttons', () => {
      render(<Docs initialSlug="getting-started" />);

      const nextBtn = screen.getByRole('button', { name: /Next/i });
      fireEvent.click(nextBtn);

      expect(screen.getAllByText('Installation Guide').length).toBeGreaterThan(0);

      const prevBtn = screen.getByRole('button', { name: /Previous/i });
      fireEvent.click(prevBtn);

      expect(screen.getAllByText('Getting Started with Archon').length).toBeGreaterThan(0);
    });

    it('launches playground with presetId from documentation preset card', () => {
      const mockLaunch = vi.fn();
      render(<Docs initialSlug="architectural-presets" onOpenPlayground={mockLaunch} />);

      const launchBtn = screen.getByRole('button', { name: /Launch Playground/i });
      fireEvent.click(launchBtn);

      expect(mockLaunch).toHaveBeenCalledWith('cleanArchitecture');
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

  describe('Markdown DocViewer XSS Safety & Token Rendering', () => {
    it('renders headings with copyable anchor links and inline formatting in h1', () => {
      const testMd = '# Title with `code`\n\n## Quick Installation\n\nRun the install command.';
      render(<DocViewer markdown={testMd} />);

      expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Title with code');
      expect(screen.getByText('Quick Installation')).toBeInTheDocument();
      expect(screen.getByLabelText('Link to Quick Installation')).toBeInTheDocument();
    });

    it('neutralizes raw HTML and javascript: links without dangerouslySetInnerHTML', () => {
      const hostileMd = `
[bad link](javascript:alert(1))
[safe link](https://example.com)

<script>window.__xss = true;</script>
<img src=x onerror="alert(1)" />
`;
      const { container } = render(<DocViewer markdown={hostileMd} />);

      const badAnchors = container.querySelectorAll('a[href^="javascript:"]');
      expect(badAnchors.length).toBe(0);
      expect(container.querySelector('script')).toBeNull();
      expect(container.querySelector('img[onerror]')).toBeNull();

      const safeAnchor = container.querySelector('a[href="https://example.com/"]');
      expect(safeAnchor).not.toBeNull();
      expect(safeAnchor).toHaveAttribute('rel', 'noopener noreferrer');
    });

    it('renders nested lists recursively', () => {
      const nestedMd = `
- Parent item
  - Nested child A
  - Nested child B
`;
      render(<DocViewer markdown={nestedMd} />);
      expect(screen.getByText('Parent item')).toBeInTheDocument();
      expect(screen.getByText('Nested child A')).toBeInTheDocument();
      expect(screen.getByText('Nested child B')).toBeInTheDocument();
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
      expect(screen.getByText(/archon/)).toBeInTheDocument();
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
| error | 2 |
`;
      render(<DocViewer markdown={tableMd} />);

      expect(screen.getByText('Command')).toBeInTheDocument();
      expect(screen.getByText('Exit Code')).toBeInTheDocument();
      expect(screen.getByText('check')).toBeInTheDocument();
      expect(screen.getByText('error')).toBeInTheDocument();
    });
  });

  describe('Client-Side Search Modal (SearchModal)', () => {
    it('filters articles by title, tag, and keyword instantly using accessible buttons', () => {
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
      fireEvent.change(input, { target: { value: 'sarif' } });

      const results = screen.getAllByTestId('search-result-item');
      expect(results.length).toBeGreaterThan(0);
      expect(results[0].tagName).toBe('BUTTON');
      expect(screen.getByText('CI/CD & Baseline Migration')).toBeInTheDocument();

      const ciResult = screen
        .getByText('CI/CD & Baseline Migration')
        .closest('[data-testid="search-result-item"]');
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

      fireEvent.keyDown(input, { key: 'ArrowDown' });
      fireEvent.keyDown(input, { key: 'Enter' });

      expect(mockSelect).toHaveBeenCalled();
      expect(mockClose).toHaveBeenCalled();
    });

    it('closes when pressing Escape', () => {
      const mockClose = vi.fn();

      render(
        <SearchModal
          isOpen={true}
          onClose={mockClose}
          onSelectResult={vi.fn()}
        />
      );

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
