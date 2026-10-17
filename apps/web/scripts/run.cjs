#!/usr/bin/env node
const fs = require('fs');
const { execSync, spawnSync } = require('child_process');

if (process.platform === 'win32' && process.cwd().includes('Lenovo')) {
  try {
    if (!fs.existsSync('W:/Archon')) {
      execSync('subst W: C:\\Users\\Dev2\\Documents\\workspace', { stdio: 'ignore' });
    }
    process.chdir('W:/Archon/apps/web');
  } catch (e) {
    // fallback if subst cannot run
  }
}

const args = process.argv.slice(2);
if (args.length === 0) {
  process.exit(0);
}

const bin = process.platform === 'win32' ? `${args[0]}.cmd` : args[0];
const result = spawnSync(bin, args.slice(1), { stdio: 'inherit', shell: true });
process.exit(result.status ?? 0);
