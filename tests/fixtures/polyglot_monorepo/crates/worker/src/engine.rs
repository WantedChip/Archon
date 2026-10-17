pub struct Engine {
    pub workers: usize,
}

impl Engine {
    pub fn new(workers: usize) -> Self {
        Self { workers }
    }
}
