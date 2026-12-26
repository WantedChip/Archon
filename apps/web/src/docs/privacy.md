# Privacy & Security Policy

Archon is engineered as a **local-first, zero-telemetry architectural linter and dependency graph tool**. Source code, AST data, dependency graphs, and configuration files stay on your machine or CI runner.

---

## Core Privacy Guarantees

1. **Zero Data Exfiltration:** Source files, paths, dependency graphs, and rule configs are never transmitted to external servers.
2. **Zero Telemetry & Analytics:** Neither the native CLI (`archon`), LSP server (`archon lsp`), nor web application collects analytics, usage metrics, or crash reports.
3. **Local Execution:** Native AST parsing (Tree-Sitter) and graph evaluation (`petgraph`) run locally in the CLI/LSP. The interactive browser playground runs a client-side TypeScript simulation directly in browser memory.
4. **Air-Gapped Operation:** The native CLI and LSP require no internet access to check repositories, manage baselines, compute impact reports, or generate SARIF outputs.

---

## Subsystem Architecture & Security Posture

### 1. Command-Line Interface (`archon`)
- **No Network Stack:** The CLI does not bundle HTTP client libraries for telemetry or reporting.
- **Scoped Filesystem Access:** Reads source files under the target directory while honoring ignore patterns.
- **Local Cache Isolation:** Content-hashed incremental caches are stored locally at `.archon/cache/archon_cache.bin` using non-cryptographic **XXH3** hashing. Run `archon cache clean` to delete cache files.

### 2. Language Server Protocol (`archon lsp`)
- **Standard I/O Streams:** Communicates with editors strictly via `stdin` and `stdout` JSON-RPC streams.
- **Zero Sockets:** No TCP ports or Unix sockets are opened.
- **In-Memory Telemetry:** Diagnostics and hover information are computed locally in memory.

### 3. Interactive Browser Playground
- **Client-Side TypeScript Simulation:** The live web playground currently runs a pure-TypeScript simulation engine (`src/services/archonEngine.ts`) inside browser memory to demonstrate layer boundary rules, cycle detection, and blast-radius reachability with zero network requests.
- **Separate `archon-wasm` Crate:** The workspace also contains a pure-Rust `archon-wasm` bridge crate compiled separately for `wasm32-unknown-unknown`. It is not currently bundled into the static web playground.
- **No Tracking Storage:** The web app sets no tracking cookies, analytics IDs, or authentication tokens.

### 4. Web Platform & Edge Hosting
- **Static Delivery:** Hosted as a pure static single-page application (SPA) on Cloudflare Pages with **zero third-party font CDNs or analytics scripts**.
- **Strict Content Security Policy (CSP):** Enforced via `public/_headers`:
  - `default-src 'self'`
  - `connect-src 'self'` — Blocks outbound fetch/XHR/WebSocket connections to external origins.
  - `script-src 'self' 'wasm-unsafe-eval'` — Permits only first-party scripts and WebAssembly compilation.
  - `style-src 'self' 'unsafe-inline'` and `font-src 'self' data:` — No external font or stylesheet origins.
  - `frame-ancestors 'none'` — Prevents framing/clickjacking.
  - `object-src 'none'` — Disables plugin execution.

---

## Regulatory & Air-Gapped Suitability

- **GDPR (EU 2016/679):** Collects no personal data (PII).
- **CCPA / CPRA:** Collects, sells, or shares no personal information.
- **Air-Gapped Environments:** CLI and LSP operate completely offline.

---

## Independent Verification & Auditing

### 1. Inspect Binary Symbols
```bash
nm $(which archon) | grep -E "connect|socket|getaddrinfo"
```

### 2. Trace Network Syscalls (Linux)
```bash
strace -f -e trace=network archon check
```

### 3. Packet Capture
```bash
sudo tcpdump -i any -n "not port 22" -w archon_audit.pcap &
archon check --strict
kill %1
tcpdump -r archon_audit.pcap
```

---

## Contact & Vulnerability Reporting

- **Issues & Security Reports:** [https://github.com/WantedChip/archon/issues](https://github.com/WantedChip/archon/issues)
- **License:** MIT OR Apache-2.0 Dual License (Copyright &copy; 2026 WantedChip)
