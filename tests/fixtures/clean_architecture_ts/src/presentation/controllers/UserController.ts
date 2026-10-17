import { SqlUserRepository } from '../../infrastructure/database/SqlUserRepository';
import { CreateUser } from '../../application';

export class UserController {
  constructor(
    private readonly createUser: CreateUser,
    private readonly directDb: SqlUserRepository
  ) {}

  public async handle(id: string, name: string): Promise<string> {
    const user = await this.createUser.execute(id, name);
    return `User created: ${user.name}`;
  }
}
