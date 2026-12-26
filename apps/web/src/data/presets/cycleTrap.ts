import { Preset } from './types';

export const cycleTrapPreset: Preset = {
  id: 'cycleTrap',
  name: 'Circular Import Trap',
  description: 'Intentionally cyclic architecture demonstrating Tarjan Strongly Connected Components (SCC) cycle detection.',
  tag: 'TARJAN SCC • CYCLE DETECTOR',
  defaultActiveFile: 'modules/auth.ts',
  files: {
    'archon.config.json': JSON.stringify(
      {
        $schema: 'https://archon.dev/schema.v1.json',
        version: '1',
        layers: [
          { name: 'modules', patterns: ['**/modules/**', 'modules/**'] },
        ],
        rules: [],
        cycles: {
          enabled: true,
          severity: 'error',
          max_depth: 10,
          ignore_type_only: false,
        },
      },
      null,
      2
    ),
    'modules/auth.ts': `// Cyclic Step 1: auth depends on session
import { validateSession } from './session';

export function authenticate(userId: string, token: string): boolean {
  return validateSession(userId, token);
}

export function getSystemMasterKey(): string {
  return 'archon_secret_master_key';
}
`,
    'modules/session.ts': `// Cyclic Step 2: session depends on token
import { verifyJwtToken } from './token';

export function validateSession(userId: string, token: string): boolean {
  return verifyJwtToken(token) && userId.length > 0;
}

export function invalidateSession(sessionId: string): void {
  console.log('Session destroyed:', sessionId);
}
`,
    'modules/token.ts': `// Cyclic Step 3: token imports back from auth (creating 3-node cycle!)
import { getSystemMasterKey } from './auth';

export function verifyJwtToken(token: string): boolean {
  const masterKey = getSystemMasterKey();
  return token.startsWith('ey') && masterKey.length > 0;
}
`,
  },
};
