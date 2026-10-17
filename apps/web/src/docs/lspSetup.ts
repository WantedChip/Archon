import { DocArticle } from './types';

export const lspSetupDoc: DocArticle = {
  id: 'lsp-setup',
  title: 'LSP & Editor Setup',
  category: 'Integrations',
  categoryOrder: 5,
  description:
    'Integrate Archon into VS Code, Cursor, Neovim, and IntelliJ IDEA for real-time in-editor boundary diagnostics, hover permissions, and 1-click code actions.',
  readTime: '4 min read',
  keywords: [
    'lsp',
    'language server',
    'editor',
    'vscode',
    'cursor',
    'neovim',
    'nvim-lspconfig',
    'intellij',
    'jetbrains',
    'diagnostics',
    'squiggles',
    'code actions',
    'hover',
    'settings.json',
  ],
  previous: { id: 'cli-reference', title: 'CLI Command Reference' },
  next: { id: 'ci-migration', title: 'CI/CD & Baseline Migration' },
  sections: [
    {
      id: 'lsp-capabilities',
      title: 'In-Editor Sentinel Capabilities',
      description: 'Instant feedback directly in your IDE as you write imports.',
      blocks: [
        {
          type: 'paragraph',
          text: 'The Archon LSP daemon (`archon lsp --stdio`) operates as a lightweight, background language server speaking standard JSON-RPC 2.0. It provides three primary real-time capabilities:',
        },
        {
          type: 'list',
          items: [
            '**Sub-5ms Real-Time Squiggles:** Instant red squiggles under illegal cross-layer imports or circular dependency chains as you type.',
            '**Rich Hover Telemetry:** Hovering over an import displays a complete layer permission table showing allowed and forbidden targets, matching rules, and module dependencies.',
            '**Downstream Blast-Radius Hover:** Hovering over exported functions or classes computes transitive callers, impacted test suites, and codebase percentage.',
            '**1-Click Code Actions:** Pressing `Cmd+.` or `Ctrl+.` provides automated fixes to reroute deep imports to public barrel facades or insert scoped inline ignore pragmas.',
          ],
        },
      ],
    },
    {
      id: 'vscode-cursor',
      title: 'VS Code & Cursor Configuration',
      description: 'Configure Archon using the official extension or generic LSP client.',
      blocks: [
        {
          type: 'paragraph',
          text: 'In VS Code and Cursor, you can configure Archon via the workspace `.vscode/settings.json` file:',
        },
        {
          type: 'code',
          language: 'json',
          code: `{
  "archon.lsp.enable": true,
  "archon.lsp.binaryPath": "archon",
  "archon.lsp.args": ["lsp", "--stdio"],
  "archon.lsp.filetypes": [
    "typescript",
    "typescriptreact",
    "javascript",
    "javascriptreact",
    "python",
    "go",
    "rust"
  ],
  "archon.lsp.debounceMs": 100
}`,
          title: '.vscode/settings.json',
          caption: 'Editor configuration launching archon lsp over stdio.',
        },
      ],
    },
    {
      id: 'neovim-setup',
      title: 'Neovim (`nvim-lspconfig`) Setup',
      description: 'Full Lua configuration for Neovim 0.8+ with native LSP client.',
      blocks: [
        {
          type: 'paragraph',
          text: 'Neovim users can register Archon directly into `nvim-lspconfig`. Add the following Lua snippet to your `init.lua` or `lua/plugins/lsp.lua`:',
        },
        {
          type: 'code',
          language: 'lua',
          code: `local lspconfig = require('lspconfig')
local configs = require('lspconfig.configs')

-- Register Archon custom language server definition
if not configs.archon then
  configs.archon = {
    default_config = {
      cmd = { 'archon', 'lsp', '--stdio' },
      filetypes = {
        'typescript',
        'typescriptreact',
        'javascript',
        'javascriptreact',
        'python',
        'go',
        'rust',
      },
      root_dir = lspconfig.util.root_pattern('archon.config.json', '.git'),
      settings = {},
    },
  }
end

-- Initialize Archon with your standard LSP keymaps and capabilities
lspconfig.archon.setup({
  on_attach = function(client, bufnr)
    local opts = { noremap = true, silent = true, buffer = bufnr }
    vim.keymap.set('n', 'K', vim.lsp.buf.hover, opts)
    vim.keymap.set('n', '<leader>ca', vim.lsp.buf.code_action, opts)
  end,
})`,
          title: '~/.config/nvim/lua/lsp.lua',
          caption: 'Registers archon lsp as a first-class language server in Neovim.',
        },
      ],
    },
    {
      id: 'intellij-setup',
      title: 'JetBrains IDEs (IntelliJ IDEA, WebStorm, PyCharm)',
      description: 'Configure Archon using JetBrains native LSP Support plugin.',
      blocks: [
        {
          type: 'paragraph',
          text: 'In JetBrains IDEs (Ultimate Edition with LSP Support enabled):',
        },
        {
          type: 'list',
          items: [
            'Open **Settings / Preferences** > **Languages & Frameworks** > **Language Servers**.',
            'Click **+ (Add)** and choose **User-defined Language Server**.',
            'Set **Server Name** to `Archon`.',
            'Set **Command** to `archon` with arguments `lsp --stdio`.',
            'In **File Patterns**, enter: `*.ts;*.tsx;*.js;*.jsx;*.py;*.go;*.rs`.',
            'Click **Apply** and verify green connection indicator in the status bar.',
          ],
        },
      ],
    },
  ],
};
