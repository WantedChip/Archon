export interface ApiResponse<T> {
  data: T;
  status: number;
}

export async function fetchUsers(): Promise<ApiResponse<string[]>> {
  return {
    data: ["Alice", "Bob"],
    status: 200,
  };
}
