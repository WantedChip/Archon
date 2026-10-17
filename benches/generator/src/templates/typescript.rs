//! TypeScript and TSX code templates for Clean Architecture layers.

use crate::rng::DeterministicRng;

/// Generates TypeScript files for a Clean Architecture package.
#[derive(Debug)]
pub struct TypeScriptTemplate;

impl TypeScriptTemplate {
    /// Generates domain entity declarations.
    pub fn generate_domain_entities(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 500);
        out.push_str("/**\n * Clean Architecture: Domain Layer - Entities\n */\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"export interface UserEntity{i} {{
  readonly id: string;
  readonly username: string;
  readonly email: string;
  readonly isActive: boolean;
  readonly createdAt: Date;
  readonly metadata: Record<string, string>;
}}

export class User{i} implements UserEntity{i} {{
  constructor(
    public readonly id: string,
    public readonly username: string,
    public readonly email: string,
    public readonly isActive: boolean = true,
    public readonly createdAt: Date = new Date(),
    public readonly metadata: Record<string, string> = {{}}
  ) {{}}

  public validate(): boolean {{
    return this.id.length > 0 && this.username.length > 0 && this.email.includes('@');
  }}

  public deactivate(): User{i} {{
    return new User{i}(this.id, this.username, this.email, false, this.createdAt, this.metadata);
  }}

  public updateEmail(newEmail: string): User{i} {{
    return new User{i}(this.id, this.username, newEmail, this.isActive, this.createdAt, this.metadata);
  }}

  public toJSON(): Record<string, unknown> {{
    return {{
      id: this.id,
      username: this.username,
      email: this.email,
      isActive: this.isActive,
      createdAt: this.createdAt.toISOString(),
      metadata: this.metadata,
    }};
  }}
}}

"#
            ));
        }

        out
    }

    /// Generates domain value objects.
    pub fn generate_domain_value_objects(
        items_count: usize,
        _rng: &mut DeterministicRng,
    ) -> String {
        let mut out = String::with_capacity(items_count * 400);
        out.push_str("/**\n * Clean Architecture: Domain Layer - Value Objects\n */\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"export class EmailAddress{i} {{
  private readonly value: string;

  constructor(raw: string) {{
    const trimmed = raw.trim();
    if (!trimmed.includes('@')) {{
      throw new Error(`Invalid email address: ${{raw}}`);
    }}
    this.value = trimmed.toLowerCase();
  }}

  public getValue(): string {{
    return this.value;
  }}

  public equals(other: EmailAddress{i}): boolean {{
    return this.value === other.getValue();
  }}

  public toString(): string {{
    return this.value;
  }}
}}

export class MonetaryAmount{i} {{
  constructor(
    public readonly amount: number,
    public readonly currency: string = 'USD'
  ) {{
    if (amount < 0) {{
      throw new Error('Amount cannot be negative');
    }}
  }}

  public add(other: MonetaryAmount{i}): MonetaryAmount{i} {{
    if (this.currency !== other.currency) {{
      throw new Error('Currency mismatch');
    }}
    return new MonetaryAmount{i}(this.amount + other.amount, this.currency);
  }}

  public format(): string {{
    return `${{this.currency}} ${{this.amount.toFixed(2)}}`;
  }}
}}

"#
            ));
        }

        out
    }

    /// Generates domain repository interfaces.
    pub fn generate_domain_repository(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 300);
        out.push_str("/**\n * Clean Architecture: Domain Layer - Repository Interfaces\n */\n\n");
        out.push_str("import { User0 } from './entities';\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"export interface UserRepository{i} {{
  findById(id: string): Promise<User0 | null>;
  findByEmail(email: string): Promise<User0 | null>;
  save(user: User0): Promise<void>;
  delete(id: string): Promise<boolean>;
  list(offset: number, limit: number): Promise<User0[]>;
  count(): Promise<number>;
}}

export interface AggregateRootRepository{i}<T> {{
  load(id: string): Promise<T | null>;
  persist(aggregate: T): Promise<void>;
  remove(id: string): Promise<void>;
}}

"#
            ));
        }

        out
    }

    /// Generates domain events.
    pub fn generate_domain_events(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 250);
        out.push_str("/**\n * Clean Architecture: Domain Layer - Events\n */\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"export interface DomainEvent{i} {{
  readonly eventId: string;
  readonly aggregateId: string;
  readonly eventType: string;
  readonly occurredOn: Date;
  readonly payload: Record<string, unknown>;
}}

export class UserCreatedEvent{i} implements DomainEvent{i} {{
  public readonly eventType = 'UserCreated';
  public readonly occurredOn = new Date();

  constructor(
    public readonly eventId: string,
    public readonly aggregateId: string,
    public readonly payload: {{ username: string; email: string }}
  ) {{}}
}}

"#
            ));
        }

        out
    }

    /// Generates domain barrel index.
    pub fn generate_domain_index() -> String {
        r#"export * from './entities';
export * from './value_objects';
export * from './repository';
export * from './events';
"#
        .to_string()
    }

    /// Generates application DTOs.
    pub fn generate_app_dtos(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 300);
        out.push_str("/**\n * Clean Architecture: Application Layer - DTOs\n */\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"export interface CreateUserRequestDto{i} {{
  username: string;
  email: string;
  metadata?: Record<string, string>;
}}

export interface UserResponseDto{i} {{
  id: string;
  username: string;
  email: string;
  isActive: boolean;
  createdAt: string;
}}

export interface PaginatedResultDto{i}<T> {{
  items: T[];
  total: number;
  offset: number;
  limit: number;
}}

"#
            ));
        }

        out
    }

    /// Generates application use cases.
    pub fn generate_app_use_cases(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 450);
        out.push_str("/**\n * Clean Architecture: Application Layer - Use Cases\n */\n\n");
        out.push_str("import { User0 } from '../domain/entities';\n");
        out.push_str("import { UserRepository0 } from '../domain/repository';\n");
        out.push_str("import { CreateUserRequestDto0, UserResponseDto0 } from './dto';\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"export class CreateUserUseCase{i} {{
  constructor(private readonly userRepo: UserRepository0) {{}}

  public async execute(request: CreateUserRequestDto0): Promise<UserResponseDto0> {{
    const id = `usr_${{Date.now()}}_${{Math.random().toString(36).substr(2, 9)}}`;
    const user = new User0(id, request.username, request.email, true, new Date(), request.metadata ?? {{}});
    await this.userRepo.save(user);

    return {{
      id: user.id,
      username: user.username,
      email: user.email,
      isActive: user.isActive,
      createdAt: user.createdAt.toISOString(),
    }};
  }}
}}

export class GetUserDetailsUseCase{i} {{
  constructor(private readonly userRepo: UserRepository0) {{}}

  public async execute(id: string): Promise<UserResponseDto0 | null> {{
    const user = await this.userRepo.findById(id);
    if (!user) {{
      return null;
    }}
    return {{
      id: user.id,
      username: user.username,
      email: user.email,
      isActive: user.isActive,
      createdAt: user.createdAt.toISOString(),
    }};
  }}
}}

"#
            ));
        }

        out
    }

    /// Generates application barrel index.
    pub fn generate_app_index() -> String {
        r#"export * from './dto';
export * from './use_cases';
"#
        .to_string()
    }

    /// Generates infrastructure database repositories.
    pub fn generate_infra_database(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 450);
        out.push_str(
            "/**\n * Clean Architecture: Infrastructure Layer - Database Repositories\n */\n\n",
        );
        out.push_str("import { User0 } from '../domain/entities';\n");
        out.push_str("import { UserRepository0 } from '../domain/repository';\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"export class PostgresUserRepository{i} implements UserRepository0 {{
  private readonly store: Map<string, User0> = new Map();

  public async findById(id: string): Promise<User0 | null> {{
    return this.store.get(id) || null;
  }}

  public async findByEmail(email: string): Promise<User0 | null> {{
    for (const user of this.store.values()) {{
      if (user.email === email) {{
        return user;
      }}
    }}
    return null;
  }}

  public async save(user: User0): Promise<void> {{
    this.store.set(user.id, user);
  }}

  public async delete(id: string): Promise<boolean> {{
    return this.store.delete(id);
  }}

  public async list(offset: number, limit: number): Promise<User0[]> {{
    return Array.from(this.store.values()).slice(offset, offset + limit);
  }}

  public async count(): Promise<number> {{
    return this.store.size;
  }}
}}

"#
            ));
        }

        out
    }

    /// Generates infrastructure HTTP client adapters.
    pub fn generate_infra_client(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 300);
        out.push_str("/**\n * Clean Architecture: Infrastructure Layer - HTTP Clients\n */\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"export class HttpNotificationClient{i} {{
  constructor(private readonly baseUrl: string = 'https://api.internal.network') {{}}

  public async sendAlert(recipient: string, message: string): Promise<boolean> {{
    if (!recipient || !message) {{
      return false;
    }}
    return true;
  }}

  public async ping(): Promise<boolean> {{
    return true;
  }}
}}

export class ExternalAuditLogClient{i} {{
  public async logAction(action: string, actor: string, details: Record<string, unknown>): Promise<void> {{
    // Internal telemetry emit
  }}
}}

"#
            ));
        }

        out
    }

    /// Generates infrastructure barrel index.
    pub fn generate_infra_index() -> String {
        r#"export * from './database';
export * from './client';
"#
        .to_string()
    }

    /// Generates UI route controllers.
    pub fn generate_ui_routes(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 400);
        out.push_str("/**\n * Clean Architecture: UI/API Layer - Route Handlers\n */\n\n");
        out.push_str("import { CreateUserUseCase0, GetUserDetailsUseCase0 } from '../application/use_cases';\n");
        out.push_str("import { CreateUserRequestDto0 } from '../application/dto';\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"export class UserApiController{i} {{
  constructor(
    private readonly createUserUseCase: CreateUserUseCase0,
    private readonly getUserDetailsUseCase: GetUserDetailsUseCase0
  ) {{}}

  public async handleCreate(body: CreateUserRequestDto0): Promise<{{ status: number; data?: unknown; error?: string }}> {{
    try {{
      const result = await this.createUserUseCase.execute(body);
      return {{ status: 201, data: result }};
    }} catch (err) {{
      return {{ status: 400, error: (err as Error).message }};
    }}
  }}

  public async handleGetById(id: string): Promise<{{ status: number; data?: unknown }}> {{
    const result = await this.getUserDetailsUseCase.execute(id);
    if (!result) {{
      return {{ status: 404 }};
    }}
    return {{ status: 200, data: result }};
  }}
}}

"#
            ));
        }

        out
    }

    /// Generates UI React TSX components.
    pub fn generate_ui_components(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 400);
        out.push_str("/**\n * Clean Architecture: UI Layer - React Components\n */\n\n");
        out.push_str("import React from 'react';\n");
        out.push_str("import { User0 } from '../domain/entities';\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"export interface UserCardProps{i} {{
  user: User0;
  onSelect?: (id: string) => void;
}}

export const UserCardComponent{i}: React.FC<UserCardProps{i}> = ({{ user, onSelect }}) => {{
  return (
    <div className="user-card-panel" data-testid={{`user-${{user.id}}`}}>
      <header className="user-card-header">
        <h3 className="user-username">{{user.username}}</h3>
        <span className={{`status-badge ${{user.isActive ? 'active' : 'inactive'}}`}}>
          {{user.isActive ? 'Active' : 'Suspended'}}
        </span>
      </header>
      <div className="user-details">
        <p className="user-email">{{user.email}}</p>
      </div>
      <footer className="user-card-footer">
        <button type="button" onClick={{() => onSelect && onSelect(user.id)}}>
          View Details
        </button>
      </footer>
    </div>
  );
}};

"#
            ));
        }

        out
    }

    /// Generates UI barrel index.
    pub fn generate_ui_index() -> String {
        r#"export * from './routes';
export * from './components';
"#
        .to_string()
    }

    /// Generates intentional domain leak violation.
    pub fn generate_intentional_domain_leak() -> String {
        r#"/**
 * INTENTIONAL ARCHITECTURAL VIOLATION
 * Domain layer must not import concrete database adapters from Infrastructure.
 */
import { PostgresUserRepository0 } from '../infrastructure/database';

export class LeakedDomainAdapterService {
  constructor(private readonly infraRepo: PostgresUserRepository0) {}

  public performViolatingDirectQuery(): boolean {
    return this.infraRepo !== null;
  }
}
"#
        .to_string()
    }

    /// Generates intentional circular import cycle file A.
    pub fn generate_cycle_a() -> String {
        r#"/**
 * INTENTIONAL ARCHITECTURAL VIOLATION: Circular Dependency Loop Step A
 */
import { CycleBHandler } from './cycle_b';

export class CycleAHandler {
  private peer: CycleBHandler | null = null;

  public setPeer(peer: CycleBHandler): void {
    this.peer = peer;
  }

  public ping(): string {
    return 'pong-a';
  }
}
"#
        .to_string()
    }

    /// Generates intentional circular import cycle file B.
    pub fn generate_cycle_b() -> String {
        r#"/**
 * INTENTIONAL ARCHITECTURAL VIOLATION: Circular Dependency Loop Step B
 */
import { CycleAHandler } from './cycle_a';

export class CycleBHandler {
  private peer: CycleAHandler | null = null;

  public setPeer(peer: CycleAHandler): void {
    this.peer = peer;
  }

  public ping(): string {
    return 'pong-b';
  }
}
"#
        .to_string()
    }

    /// Generates package.json.
    pub fn generate_package_json(pkg_name: &str) -> String {
        format!(
            r#"{{
  "name": "@{pkg_name}",
  "version": "1.0.0",
  "private": true,
  "main": "src/index.ts",
  "types": "src/index.ts",
  "dependencies": {{
    "react": "^18.2.0"
  }},
  "devDependencies": {{
    "@types/react": "^18.2.0",
    "typescript": "^5.4.0"
  }}
}}
"#
        )
    }

    /// Generates tsconfig.json.
    pub fn generate_tsconfig_json() -> String {
        r#"{
  "compilerOptions": {
    "target": "ES2022",
    "module": "CommonJS",
    "moduleResolution": "node",
    "jsx": "react",
    "declaration": true,
    "strict": true,
    "esModuleInterop": true,
    "skipLibCheck": true,
    "baseUrl": ".",
    "paths": {
      "@/*": ["src/*"]
    }
  },
  "include": ["src/**/*"]
}
"#
        .to_string()
    }

    /// Generates package root index.ts.
    pub fn generate_root_index() -> String {
        r#"export * from './domain';
export * from './application';
export * from './infrastructure';
export * from './ui';
"#
        .to_string()
    }
}
