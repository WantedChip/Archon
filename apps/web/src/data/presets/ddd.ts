import { Preset } from './types';

export const dddPreset: Preset = {
  id: 'ddd',
  name: 'Domain-Driven Design (Bounded Contexts)',
  description: 'Multi-context monorepo architecture preventing cross-context coupling between Billing, Orders, and Shared Kernel.',
  tag: 'BOUNDED CONTEXTS • MODULAR',
  defaultActiveFile: 'billing/domain/invoice.ts',
  files: {
    'archon.config.json': JSON.stringify(
      {
        $schema: 'https://archon.dev/schema.v1.json',
        version: '1',
        layers: [
          { name: 'shared', patterns: ['**/shared/**', 'shared/**'] },
          { name: 'billing', patterns: ['**/billing/**', 'billing/**'] },
          { name: 'orders', patterns: ['**/orders/**', 'orders/**'] },
        ],
        rules: [
          {
            name: 'billing-context-boundary',
            from: 'billing',
            deny: ['orders'],
            severity: 'error',
            message: 'Billing bounded context must not directly import internals from Orders context',
          },
          {
            name: 'orders-context-boundary',
            from: 'orders',
            deny: ['billing'],
            severity: 'warn',
            message: 'Orders bounded context should integrate with Billing via events or shared kernel',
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
    'shared/kernel.ts': `// Shared Kernel: Ubiquitous Language primitives shared across contexts
export interface Money {
  amount: number;
  currency: 'USD' | 'EUR' | 'GBP';
}

export interface DomainEvent {
  eventId: string;
  occurredAt: number;
}
`,
    'billing/domain/invoice.ts': `import { Money } from '../../shared/kernel';

export interface InvoiceItem {
  description: string;
  charge: Money;
}

export interface Invoice {
  id: string;
  items: InvoiceItem[];
  total: Money;
  isPaid: boolean;
}
`,
    'billing/application/invoiceService.ts': `import { Invoice } from '../domain/invoice';

export class InvoiceService {
  createInvoice(id: string, amount: number): Invoice {
    return {
      id,
      items: [{ description: 'Platform Subscription', charge: { amount, currency: 'USD' } }],
      total: { amount, currency: 'USD' },
      isPaid: false,
    };
  }
}
`,
    'orders/domain/order.ts': `import { Money } from '../../shared/kernel';

export interface Order {
  orderId: string;
  total: Money;
  customerId: string;
}
`,
    'orders/infrastructure/orderRepo.ts': `import { Order } from '../domain/order';

export class OrderRepository {
  private db = new Map<string, Order>();

  async save(order: Order): Promise<void> {
    this.db.set(order.orderId, order);
  }

  async get(orderId: string): Promise<Order | null> {
    return this.db.get(orderId) || null;
  }
}
`,
  },
};
