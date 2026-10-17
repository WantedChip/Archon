// archon-ignore-next-line [domain-boundary]: approved legacy migration
import { CreateUser } from '../../application';

export class Order {
  constructor(
    public readonly id: string,
    public readonly amount: number,
    public readonly creator?: CreateUser
  ) {}
}
