# Privacy & Security Policy

Archon is engineered from first principles as an **air-gapped, zero-telemetry, zero-data-exfiltration architectural compiler and dependency graph sentinel**. We believe that source code, software architecture, and dependency graphs represent sensitive intellectual property that must **never** be transmitted to third-party servers.

---

## Core Privacy Guarantees

Archon provides four fundamental security and privacy guarantees across all tools and platforms:

1. **Zero Data Exfiltration:** Your code, file paths, AST tokens, dependency edges, and rule configurations never leave your local workstation or CI/CD container.
2. **Zero Telemetry & Analytics:** Neither the native CLI binary, Language Server (LSP) daemon, nor WebAssembly engine collects telemetry, usage metrics, or crash diagnostics.
3. **Local Sandboxed Execution:** All AST parsing, Tarjan cycle resolution, and blast-radius graph calculations execute in local memory or browser WebAssembly.
4. **Air-Gapped Operation:** Archon requires zero internet access to perform full workspace checks, generate baseline snapshots, compute blast-radius impacts, or emit SARIF diagnostics.

---

## Subsystem Architecture & Security Posture

### 1. Command-Line Interface (`archon`)
- **No Network Stack:** The native CLI binary does not compile or bundle any HTTP client libraries (such as `reqwest`, `hyper`, `ureq`, or `curl`).
- **File System Access:** Archon only reads source files within the specified repository directory, honoring `.gitignore` rules to avoid inspecting sensitive or uncommitted artifacts.
- **Cache Isolation:** Content-hashed incremental caches (`.archon.cache`) are stored solely on your local filesystem under your project root using non-cryptographic XXH3 hashing.

### 2. Language Server Protocol (`archon lsp`)
- **Standard I/O Streams:** The LSP daemon communicates with editor clients (VS Code, Cursor, Neovim, IntelliJ) strictly via asynchronous `stdin` and `stdout` JSON-RPC streams.
- **Zero Sockets:** No TCP/IP ports, loopback interfaces (`127.0.0.1`), or Unix domain sockets are created or listened on.
- **In-Memory Telemetry:** Telemetry displayed in editor hover popups (fan-in, fan-out, blast-radius reachability) is computed dynamically in-memory and rendered locally to markdown.

### 3. Interactive Web Playground (`archon-wasm`)
- **In-Browser WebAssembly Sandbox:** When using the interactive playground on `https://archon.dev/playground`, the WebAssembly module (`archon-wasm`) executes entirely within your browser's sandboxed `WebAssembly.Memory`.
- **Zero Server-Side Parsing:** Virtual workspace files and code edits are parsed and evaluated directly by the WASM compiler bridge in your browser. No source text or AST data is sent across the network.
- **No Tracking Cookies:** The web application sets no cookies, authentication tokens, or tracking IDs in `localStorage` or `sessionStorage`.

### 4. Web Platform & Edge Hosting
- **Static Edge Delivery:** `archon.dev` is hosted as a pure static single-page application (SPA) on Cloudflare Pages.
- **No Third-Party Analytics:** The site includes zero Google Analytics, PostHog, Segment, Mixpanel, or advertising pixels.
- **Strict Content Security Policy (CSP):** The site enforces strict security headers:
  - `connect-src 'self'` — Prevents browser scripts from opening connections to external origins.
  - `script-src 'self' 'wasm-unsafe-eval'` — Restricts executable scripts strictly to first-party code and compiled WebAssembly.
  - `frame-ancestors 'none'` — Prevents clickjacking and unauthorized embedding in iframes.
  - `object-src 'none'` — Blocks plugins and Flash extensions.

---

## Enterprise & Air-Gapped Compliance

Archon is designed for high-security environments:

- **Proprietary Intellectual Property:** Safe for proprietary enterprise codebases and classified projects.
- **Air-Gapped Workstations:** Operates without network connectivity; completely functional on isolated networks without internet gateways.
- **Regulatory Compliance:**
  - **GDPR (EU 2016/679):** Fully compliant. Archon processes no personally identifiable information (PII).
  - **CCPA / CPRA:** Fully compliant. Zero personal data is collected, sold, or shared.
  - **SOC 2 & ISO 27001 Environments:** Archon introduces zero data transmission risk to existing compliance boundaries.

---

## Independent Verification & Auditing

Security teams and enterprise compliance auditors can independently verify our zero-telemetry posture:

### 1. Inspect Compiled Binary Symbols
Verify that no network socket or connection symbols exist in the binary:
```bash
# Unix (Linux / macOS)
nm $(which archon) | grep -E "connect|socket|getaddrinfo"
```

### 2. Verify Zero Network System Calls with `strace`
Confirm that `archon check` makes no network-related system calls during execution:
```bash
strace -f -e trace=network archon check
```

### 3. Network Packet Inspection with `tcpdump`
Capture network packets while running a complete architectural audit:
```bash
# Capture packets on all interfaces
sudo tcpdump -i any -n "not port 22" -w archon_audit.pcap &
archon check --strict
kill %1
# Verify 0 packets were generated
tcpdump -r archon_audit.pcap
```

---

## Contact & Vulnerability Reporting

If you have questions regarding our privacy architecture or discover a potential security concern, please submit a report through our GitHub repository:

- **Security Advisory & Issues:** [https://github.com/WantedChip/archon/issues](https://github.com/WantedChip/archon/issues)
- **License:** MIT OR Apache-2.0 Dual License (Copyright &copy; 2026 WantedChip)
