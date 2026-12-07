//! The parsed-template cache.
//!
//! Templates are parsed once and shared as `Arc<Compiled>`. With reload on (development), each
//! use first compares the loader's [`Stamp`] for the template with the cached one and reparses
//! only when it changed. The cache holds at most `capacity` templates and evicts the least
//! recently used. Parse errors are never cached, so a fixed template loads on the next render.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError, RwLock};

use crate::loader::{Loader, Stamp, ViewName};
use crate::renderer::Compiled;
use crate::{Error, engine::load_error};

/// The number of templates the cache keeps by default.
///
/// ```
/// use rustblade::{DEFAULT_CACHE_CAPACITY, RustBlade};
///
/// assert_eq!(DEFAULT_CACHE_CAPACITY, 1024);
/// // A site with many views keeps more of them parsed.
/// let engine = RustBlade::builder().cache_capacity(4 * DEFAULT_CACHE_CAPACITY).build();
/// ```
pub const DEFAULT_CACHE_CAPACITY: usize = 1024;

struct Entry {
    template: Arc<Compiled>,
    stamp: Option<Stamp>,
    used: AtomicU64,
}

pub(crate) struct Cache {
    entries: RwLock<HashMap<ViewName, Entry>>,
    capacity: usize,
    clock: AtomicU64,
}

impl Cache {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            entries: RwLock::default(),
            capacity,
            clock: AtomicU64::new(0),
        }
    }

    fn tick(&self) -> u64 {
        self.clock.fetch_add(1, Ordering::Relaxed)
    }

    pub(crate) fn clear(&self) {
        self.entries
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    pub(crate) fn len(&self) -> usize {
        self.entries
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// The parsed template `name`, from the cache when it is current.
    pub(crate) fn get(
        &self,
        name: &ViewName,
        loader: &dyn Loader,
        reload: bool,
        directives: &rustblade_core::directives::CustomDirectives,
    ) -> Result<Arc<Compiled>, Error> {
        let stamp = if reload { loader.stamp(name) } else { None };
        {
            let entries = self.entries.read().unwrap_or_else(PoisonError::into_inner);
            if let Some(entry) = entries.get(name) {
                if !reload || (stamp.is_some() && entry.stamp == stamp) {
                    entry.used.store(self.tick(), Ordering::Relaxed);
                    return Ok(Arc::clone(&entry.template));
                }
            }
        }

        // Load and parse outside the lock; a concurrent render of the same template may parse
        // it too, and the last one stored wins.
        let source = loader.load(name).map_err(load_error)?;
        let template = Arc::new(Compiled::parse(
            name.to_string(),
            source.path,
            source.text,
            directives,
        )?);
        if self.capacity == 0 {
            return Ok(template);
        }

        let mut entries = self.entries.write().unwrap_or_else(PoisonError::into_inner);
        entries.insert(
            name.clone(),
            Entry {
                template: Arc::clone(&template),
                stamp,
                used: AtomicU64::new(self.tick()),
            },
        );
        while entries.len() > self.capacity {
            let oldest = entries
                .iter()
                .min_by_key(|(_, entry)| entry.used.load(Ordering::Relaxed))
                .map(|(name, _)| name.clone());
            match oldest {
                Some(oldest) => entries.remove(&oldest),
                None => break,
            };
        }
        Ok(template)
    }
}
