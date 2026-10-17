use crate::engine::Engine;

pub struct CoreWorker {
    pub engine: Engine,
}

impl CoreWorker {
    pub fn new() -> Self {
        Self {
            engine: Engine::new(4),
        }
    }
}
