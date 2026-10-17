use std::collections::{HashMap, HashSet};
pub use crate::domain::model::Entity;
pub use crate::ports::{InboundPort, OutboundPort};

// archon-ignore-next-line [infrastructure-boundary]
use crate::infrastructure::database::DbPool;

pub struct ApplicationService {
    pool: DbPool,
    cache: HashMap<String, Entity>,
}

impl ApplicationService {
    pub fn new(pool: DbPool) -> Self {
        Self {
            pool,
            cache: HashMap::new(),
        }
    }

    pub fn execute(&mut self, id: &str) -> Option<&Entity> {
        self.cache.get(id)
    }
}
