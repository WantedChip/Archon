import { User } from '../../domain';
import { UserRepositoryPort } from '../ports/UserRepositoryPort';

export class CreateUser {
  constructor(private readonly userRepo: UserRepositoryPort) {}

  public async execute(id: string, name: string): Promise<User> {
    const user = new User(id, name);
    await this.userRepo.save(user);
    return user;
  }
}
