import { SqlUserRepository } from '../../infrastructure/database/SqlUserRepository';

export class User {
  constructor(
    public readonly id: string,
    public readonly name: string,
    private readonly repo?: SqlUserRepository
  ) {}

  public isValid(): boolean {
    return this.name.length > 0;
  }
}
