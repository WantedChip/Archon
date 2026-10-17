import { User } from '../../domain';
import { UserRepositoryPort } from '../../application';

export class SqlUserRepository implements UserRepositoryPort {
  private users: Map<string, User> = new Map();

  public async save(user: User): Promise<void> {
    this.users.set(user.id, user);
  }

  public async findById(id: string): Promise<User | null> {
    return this.users.get(id) ?? null;
  }
}
