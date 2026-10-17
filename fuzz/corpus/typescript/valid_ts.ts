import type { DomainEntity } from './domain';
import Service, { executeTask as taskFn } from './service';
export { Service };
export * from './facade';

// archon-ignore-next-line [domain-boundary]
import { DirectDatabase } from '../infrastructure/db';

export class Manager implements DomainEntity {
  private service: Service;

  constructor() {
    this.service = new Service();
  }

  public async run(): Promise<void> {
    const dynamic = await import('./lazy_module');
    dynamic.bootstrap();
    taskFn();
  }
}
