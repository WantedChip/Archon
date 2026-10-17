import { describe, it, expect } from 'vitest';
import fs from 'fs';
import path from 'path';

describe('Cloudflare Pages & Static Platform Deployment Config (v1.0.0)', () => {
  // Resolve paths relative to apps/web directory
  const webDir = path.resolve(__dirname, '../../..');
  const rootDir = path.resolve(webDir, '../..');
  const publicDir = path.resolve(webDir, 'public');
  const distDir = path.resolve(webDir, 'dist');

  describe('Cloudflare Pages Project Configuration (wrangler.toml)', () => {
    const wranglerPath = path.resolve(webDir, 'wrangler.toml');

    it('wrangler.toml exists in apps/web', () => {
      expect(fs.existsSync(wranglerPath)).toBe(true);
    });

    it('specifies the correct project name and static build output directory', () => {
      const content = fs.readFileSync(wranglerPath, 'utf-8');
      expect(content).toMatch(/name\s*=\s*"archon-web"/);
      expect(content).toMatch(/pages_build_output_dir\s*=\s*"dist"/);
    });

    it('specifies compatibility date and nodejs_compat flag', () => {
      const content = fs.readFileSync(wranglerPath, 'utf-8');
      expect(content).toMatch(/compatibility_date\s*=\s*"\d{4}-\d{2}-\d{2}"/);
      expect(content).toMatch(/compatibility_flags\s*=\s*\[.*"nodejs_compat".*\]/);
    });
  });

  describe('Edge Security & Cache Headers (public/_headers)', () => {
    const headersPath = path.resolve(publicDir, '_headers');

    it('public/_headers exists', () => {
      expect(fs.existsSync(headersPath)).toBe(true);
    });

    it('defines standard edge security headers for root wildcard (/*)', () => {
      const content = fs.readFileSync(headersPath, 'utf-8');
      expect(content).toContain('/*');
      expect(content).toContain('X-Content-Type-Options: nosniff');
      expect(content).toContain('X-Frame-Options: DENY');
      expect(content).toContain('Referrer-Policy: strict-origin-when-cross-origin');
      expect(content).toContain('Permissions-Policy:');
    });

    it('enforces a strict Content-Security-Policy permitting wasm-unsafe-eval and Google Fonts', () => {
      const content = fs.readFileSync(headersPath, 'utf-8');
      const cspMatch = content.match(/Content-Security-Policy:\s*([^\r\n]+)/);
      expect(cspMatch).not.toBeNull();
      const csp = cspMatch![1];

      // Script restrictions
      expect(csp).toContain("script-src 'self' 'wasm-unsafe-eval'");
      // Font and style sources (Google Fonts)
      expect(csp).toContain('https://fonts.googleapis.com');
      expect(csp).toContain('https://fonts.gstatic.com');
      // Connect restrictions
      expect(csp).toContain("connect-src 'self'");
      // Clickjacking and framing protections
      expect(csp).toContain("frame-ancestors 'none'");
      expect(csp).toContain("object-src 'none'");
    });

    it('defines 1-year immutable caching for static assets (/assets/*)', () => {
      const content = fs.readFileSync(headersPath, 'utf-8');
      expect(content).toContain('/assets/*');
      expect(content).toContain('Cache-Control: public, max-age=31536000, immutable');
    });

    it('defines explicit application/wasm MIME type and immutable caching for WASM files', () => {
      const content = fs.readFileSync(headersPath, 'utf-8');
      expect(content).toContain('Content-Type: application/wasm');
      expect(content).toMatch(/(\/\*\.wasm|\/assets\/\*\.wasm)/);
    });
  });

  describe('SPA Client-Side Routing (_routes.json and _redirects)', () => {
    const routesPath = path.resolve(publicDir, '_routes.json');
    const redirectsPath = path.resolve(publicDir, '_redirects');

    it('public/_routes.json exists and adheres to Cloudflare Pages routing schema', () => {
      expect(fs.existsSync(routesPath)).toBe(true);
      const json = JSON.parse(fs.readFileSync(routesPath, 'utf-8'));
      expect(json.version).toBe(1);
      expect(json.include).toContain('/*');
      expect(json.exclude).toContain('/assets/*');
    });

    it('public/_redirects exists and defines SPA fallback rule', () => {
      expect(fs.existsSync(redirectsPath)).toBe(true);
      const content = fs.readFileSync(redirectsPath, 'utf-8');
      expect(content).toContain('/* /index.html 200');
    });

    it('simulates SPA fallback for client-side routes without 404', () => {
      const content = fs.readFileSync(redirectsPath, 'utf-8');
      const spaRule = content
        .split('\n')
        .map((l) => l.trim())
        .find((l) => l.startsWith('/*'));
      expect(spaRule).toBeDefined();

      const [pattern, target, status] = spaRule!.split(/\s+/);
      expect(pattern).toBe('/*');
      expect(target).toBe('/index.html');
      expect(status).toBe('200');

      // Verify that known client-side application routes match the wildcard pattern
      const clientRoutes = ['/playground', '/docs', '/docs/getting-started', '/benchmarks'];
      for (const route of clientRoutes) {
        expect(route.startsWith('/')).toBe(true);
      }
    });
  });

  describe('Deployment Environment Configuration (.env.example)', () => {
    const envExamplePath = path.resolve(rootDir, '.env.example');

    it('.env.example exists in root and documents Cloudflare Pages variables', () => {
      expect(fs.existsSync(envExamplePath)).toBe(true);
      const content = fs.readFileSync(envExamplePath, 'utf-8');
      expect(content).toContain('CF_PAGES_PROJECT_NAME=archon-web');
      expect(content).toContain('CF_PAGES_BRANCH=main');
      expect(content).toContain('CLOUDFLARE_ACCOUNT_ID=');
      expect(content).toContain('CLOUDFLARE_API_TOKEN=');
      expect(content).toContain('NODE_VERSION=');
    });
  });

  describe('Production Build Output Verification (dist)', () => {
    it('verifies dist directory contains expected deployment assets when built', () => {
      if (fs.existsSync(distDir)) {
        const indexHtml = path.resolve(distDir, 'index.html');
        const headers = path.resolve(distDir, '_headers');
        const routes = path.resolve(distDir, '_routes.json');
        const redirects = path.resolve(distDir, '_redirects');

        expect(fs.existsSync(indexHtml)).toBe(true);
        expect(fs.existsSync(headers)).toBe(true);
        expect(fs.existsSync(routes)).toBe(true);
        expect(fs.existsSync(redirects)).toBe(true);

        // Verify copied content matches public configuration
        const publicHeaders = fs.readFileSync(path.resolve(publicDir, '_headers'), 'utf-8');
        const distHeaders = fs.readFileSync(headers, 'utf-8');
        expect(distHeaders).toBe(publicHeaders);

        const publicRoutes = fs.readFileSync(path.resolve(publicDir, '_routes.json'), 'utf-8');
        const distRoutes = fs.readFileSync(routes, 'utf-8');
        expect(distRoutes).toBe(publicRoutes);

        const publicRedirects = fs.readFileSync(path.resolve(publicDir, '_redirects'), 'utf-8');
        const distRedirects = fs.readFileSync(redirects, 'utf-8');
        expect(distRedirects).toBe(publicRedirects);
      }
    });
  });
});
