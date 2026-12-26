import { Preset } from './types';

export const hexagonalPreset: Preset = {
  id: 'hexagonal',
  name: 'Hexagonal (Ports & Adapters)',
  description: 'Alistair Cockburn Ports & Adapters architecture. The Core and Ports remain free from concrete Adapters.',
  tag: 'PORTS & ADAPTERS • INVERTED',
  defaultActiveFile: 'core/domain/order.ts',
  files: {
    'archon.config.json': JSON.stringify(
      {
        $schema: 'https://archon.dev/schema.v1.json',
        version: '1',
        layers: [
          { name: 'core', patterns: ['**/core/**', 'core/**'] },
          { name: 'ports', patterns: ['**/ports/**', 'ports/**'] },
          { name: 'adapters', patterns: ['**/adapters/**', 'adapters/**'] },
        ],
        rules: [
          {
            name: 'core-isolation',
            from: 'core',
            deny: ['adapters'],
            severity: 'error',
            message: 'Hexagonal core domain logic cannot import infrastructure adapters',
          },
          {
            name: 'ports-isolation',
            from: 'ports',
            deny: ['adapters'],
            severity: 'error',
            message: 'Ports interfaces must remain decoupled from concrete driver/driven adapters',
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
    'core/domain/order.ts': `export interface OrderItem {
  sku: string;
  quantity: number;
  price: number;
}

export interface Order {
  id: string;
  items: OrderItem[];
  total: number;
  status: 'draft' | 'placed' | 'cancelled';
}

export function calculateTotal(items: OrderItem[]): number {
  return items.reduce((acc, item) => acc + item.quantity * item.price, 0);
}
`,
    'ports/orderRepository.ts': `import { Order } from '../core/domain/order';

export interface OrderRepositoryPort {
  save(order: Order): Promise<void>;
  findById(id: string): Promise<Order | null>;
}
`,
    'adapters/inbound/orderController.ts': `import { Order } from '../../core/domain/order';
import { OrderRepositoryPort } from '../../ports/orderRepository';

export class OrderController {
  constructor(private repo: OrderRepositoryPort) {}

  async submitOrder(order: Order): Promise<{ status: string }> {
    await this.repo.save(order);
    return { status: 'acknowledged' };
  }
}
`,
    'adapters/outbound/postgresOrderRepo.ts': `import { Order } from '../../core/domain/order';
import { OrderRepositoryPort } from '../../ports/orderRepository';

export class PostgresOrderRepository implements OrderRepositoryPort {
  async save(order: Order): Promise<void> {
    console.log('Persisting order into PostgreSQL:', order.id);
  }

  async findById(id: string): Promise<Order | null> {
    return null;
  }
}
`,
  },
};
