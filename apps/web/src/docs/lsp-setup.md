# Language Server Protocol (LSP) Setup

Archon includes an embedded Language Server Protocol daemon (`archon lsp`) communicating strictly over standard I/O (`stdin`/`stdout`) with no flags required.

---

## Editor Support Matrix

| Editor / IDE | Integration Method |
| :--- | :--- |
| **VS Code / Cursor** | Generic stdio LSP client configuration pointing to `archon lsp` |
| **Neovim** | Built-in `vim.lsp.start` |
| **IntelliJ / JetBrains** | LSP4IJ / Generic LSP Plugin |
| **Helix** | `languages.toml` entry |

---

## Visual Studio Code & Cursor

Configure a stdio LSP client to launch:

```json
{
  "archon.server.path": "archon",
  "archon.server.extraArgs": ["lsp"]
}
```

---

## Neovim

Add Archon to your Neovim Lua configuration using `vim.lsp.start`:

```lua
vim.api.nvim_create_autocmd("FileType", {
  pattern = { "typescript", "typescriptreact", "javascript", "python", "go", "rust" },
  callback = function(args)
    vim.lsp.start({
      name = "archon-lsp",
      cmd = { "archon", "lsp" },
      root_dir = vim.fs.root(args.buf, { "archon.config.json", "archon.config.yaml", ".git" }),
    })
  end,
})
```

---

## JetBrains / IntelliJ IDEA

1. Open **Settings** > **Languages & Frameworks** > **Language Server Protocol** (or LSP4IJ).
2. Add a server entry:
   - **Name:** `Archon LSP`
   - **File types:** `*.ts, *.tsx, *.js, *.py, *.go, *.rs`
   - **Command:** `archon lsp`
3. Apply and reload the project.

---

## Helix

Add Archon to `~/.config/helix/languages.toml`:

```toml
[language-server.archon]
command = "archon"
args = ["lsp"]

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
Violations appear as editor diagnostics on the offending import statement with rule name, source/target layers, and message.

### 2. Code Actions (Quick-Fixes)
Press `Ctrl+.` or `Cmd+.` on a diagnostic to invoke available quick-fixes, including inserting an inline suppression pragma:

```typescript
// archon-ignore-next-line domain-isolation: reason
```

### 3. Hover Telemetry
Hovering over an import statement displays layer information, boundary status, and downstream reachability context computed in memory.
