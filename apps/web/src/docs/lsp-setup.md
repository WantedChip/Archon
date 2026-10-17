# Language Server Protocol (LSP) Setup

Archon includes an embedded Language Server Protocol (LSP) daemon (`archon lsp`) that provides real-time architectural diagnostics, hover telemetry, and automated code-action quick-fixes directly inside your code editor.

---

## Editor Support Matrix

| Editor / IDE | Status | Integration Method |
| :--- | :---: | :--- |
| **VS Code / Cursor** | Tier 1 | Archon VS Code Extension or manual stdio LSP config |
| **Neovim** | Tier 1 | Built-in `vim.lsp` or `nvim-lspconfig` |
| **IntelliJ / JetBrains** | Tier 1 | LSP4IJ / Generic LSP Plugin |
| **Helix** | Tier 1 | `languages.toml` entry |
| **Emacs** | Tier 2 | `eglot` or `lsp-mode` |

---

## Visual Studio Code & Cursor

### Installation
Search for **Archon Architecture Sentinel** in the VS Code Marketplace or open your terminal:

```bash
code --install-extension wantedchip.archon-vscode
```

### Manual Configuration (`settings.json`)
If using custom binary paths or running from source:

```json
{
  "archon.server.path": "archon",
  "archon.server.extraArgs": ["lsp", "--stdio"],
  "archon.trace.server": "messages",
  "archon.diagnostics.onType": true,
  "archon.hover.showBlastRadius": true
}
```

---

## Neovim

Add Archon to your Neovim Lua configuration using `vim.lsp.start`:

```lua
-- ~/.config/nvim/after/ftplugin/typescript.lua (or init.lua)
vim.api.nvim_create_autocmd("FileType", {
  pattern = { "typescript", "typescriptreact", "javascript", "python", "go", "rust" },
  callback = function(args)
    vim.lsp.start({
      name = "archon-lsp",
      cmd = { "archon", "lsp", "--stdio" },
      root_dir = vim.fs.root(args.buf, { "archon.config.json", ".git" }),
      settings = {
        archon = {
          strict = true,
          hoverTelemetry = true,
        },
      },
    })
  end,
})
```

---

## JetBrains / IntelliJ IDEA

1. Navigate to **Settings** (`Ctrl+Alt+S` or `Cmd+,`) > **Languages & Frameworks** > **Language Server Protocol**.
2. Click **Add Server (+)**:
   - **Name:** `Archon LSP`
   - **File types:** `*.ts, *.tsx, *.js, *.py, *.go, *.rs`
   - **Server launch command:** `archon lsp --stdio`
3. Click **Apply** and reload the project.

---

## Helix

Add Archon to `~/.config/helix/languages.toml`:

```toml
[language-server.archon]
command = "archon"
args = ["lsp", "--stdio"]

[[language]]
name = "typescript"
language-servers = ["typescript-language-server", "archon"]

[[language]]
name = "rust"
language-servers = ["rust-analyzer", "archon"]
```

---

## In-Editor Features

### 1. Real-Time Diagnostics
Violations are highlighted with red squiggly underlines the moment an unauthorized import is typed, accompanied by a precise diagnostic message:

```
[archon] Forbidden layer boundary: Layer 'domain' cannot import from 'infrastructure'.
         Defined in archon.config.json (Rule #1).
```

### 2. AST-Guided Code Actions (Quick-Fixes)
Press `Ctrl+.` or `Cmd+.` on an unauthorized import line to activate automatic remediation:

- **1-Click Facade Fix:** Automatically rewrites deep submodule imports to reference the target layer's designated facade index.
- **Add Ignore Pragma:** Automatically inserts `// archon:ignore [layer]` above the problematic statement.

### 3. Hover Telemetry
Hover your cursor over any `import` or `require` statement to display instant architectural context:

```markdown
┌────────────────────────────────────────────────────────┐
│ ARCHON TELEMETRY: src/infrastructure/db.ts            │
├────────────────────────────────────────────────────────┤
│ • Layer: infrastructure                                │
│ • Status: PERMITTED                                    │
│ • Downstream Blast Radius: 8 dependents                │
│ • Facade Export: Exported in src/infrastructure/index  │
└────────────────────────────────────────────────────────┘
```
