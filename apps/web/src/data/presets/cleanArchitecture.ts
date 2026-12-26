import { Preset } from './types';

export const cleanArchitecturePreset: Preset = {
  id: 'cleanArchitecture',
  name: 'Clean Architecture',
  description: 'Strict dependency rule: UI and Infrastructure depend on Application and Domain, with Domain completely isolated.',
  tag: '4 LAYERS • STRICT ISOLATION',
  defaultActiveFile: 'domain/user.ts',
  files: {
    'archon.config.json': JSON.stringify(
      {
        $schema: 'https://archon.dev/schema.v1.json',
        version: '1',
        layers: [
          { name: 'domain', patterns: ['**/domain/**', 'domain/**'] },
          { name: 'application', patterns: ['**/application/**', 'application/**'] },
          { name: 'infrastructure', patterns: ['**/infrastructure/**', 'infrastructure/**'] },
          { name: 'ui', patterns: ['**/ui/**', 'ui/**'] },
        ],
        rules: [
          {
            name: 'domain-isolation',
            from: 'domain',
            deny: ['application', 'infrastructure', 'ui'],
            severity: 'error',
            message: 'Domain layer must not depend on application, infrastructure, or UI layers',
          },
          {
            name: 'application-isolation',
            from: 'application',
            deny: ['infrastructure', 'ui'],
            severity: 'error',
            message: 'Application layer must not depend directly on concrete infrastructure or UI',
          },
          {
            name: 'infrastructure-boundaries',
            from: 'infrastructure',
            deny: ['ui'],
            severity: 'warn',
            message: 'Infrastructure should not depend on UI layer',
          },
        ],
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
    'domain/user.ts': `// Clean Architecture: Core Domain Entity & Repository Contract
export interface User {
  id: string;
  name: string;
  email: string;
}

export interface UserRepository {
  findById(id: string): Promise<User | null>;
  save(user: User): Promise<void>;
}
`,
    'application/userService.ts': `import { User, UserRepository } from '../domain/user';

export class UserService {
  constructor(private userRepo: UserRepository) {}

  async getUser(id: string): Promise<User | null> {
    return this.userRepo.findById(id);
  }

  async registerUser(name: string, email: string): Promise<User> {
    const user: User = { id: \`usr_\${Date.now()}\`, name, email };
    await this.userRepo.save(user);
    return user;
  }
}
`,
    'infrastructure/db.ts': `import { User, UserRepository } from '../domain/user';

export class PostgresUserRepository implements UserRepository {
  private store = new Map<string, User>();

  async findById(id: string): Promise<User | null> {
    return this.store.get(id) || null;
  }

  async save(user: User): Promise<void> {
    this.store.set(user.id, user);
  }
}
`,
    'ui/UserCard.tsx': `import React from 'react';
import { User } from '../domain/user';
import { UserService } from '../application/userService';

export interface UserCardProps {
  user: User;
  service: UserService;
}

export const UserCard: React.FC<UserCardProps> = ({ user }) => {
  return (
    <div className="p-4 bg-slate-900 border border-slate-700 rounded-md">
      <h3 className="font-bold text-white">{user.name}</h3>
      <p className="text-slate-400 text-sm">{user.email}</p>
    </div>
  );
};
`,
  },
};
