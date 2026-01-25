use std::sync::Arc;

use crate::{interner::Interner, sources::Sources};

/// The thread-local context for a compilation [`Session`].
///
/// The primary purpose of this type is to provide access to certain global resources in
/// places where passing around a full [`Session`] would be inconvenient.
pub struct SessionContext {
    /// The string interner for this compilation session.
    pub interner: Interner,
    /// The input files being compiled, along with the logic to resolve and read additional files.
    pub sources: Arc<Sources>,
}

scoped_tls::scoped_thread_local!(static CURRENT_CONTEXT: SessionContext);

impl SessionContext {
    pub fn with<F, R>(f: F) -> R
    where
        F: FnOnce(&Self) -> R,
    {
        if !CURRENT_CONTEXT.is_set() {
            panic!("no session context is set for the current thread");
        }
        CURRENT_CONTEXT.with(|ctx| f(ctx))
    }

    pub fn new(sources: Arc<Sources>) -> Self {
        let interner = Interner::new();
        Self { interner, sources }
    }

    pub fn enter<F, R>(self, f: F) -> R
    where
        F: FnOnce(&Self) -> R,
    {
        CURRENT_CONTEXT.set(&self, || f(&self))
    }
}
