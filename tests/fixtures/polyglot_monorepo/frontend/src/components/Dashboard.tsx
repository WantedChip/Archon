import { fetchUsers } from '../services/api';
import { add } from '../utils/math';

export function Dashboard(): string {
  const sum = add(10, 20);
  fetchUsers();
  return `Dashboard score: ${sum}`;
}
