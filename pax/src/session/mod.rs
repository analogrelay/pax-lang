use std::sync::Arc;

use crate::{Sources, package::PackageName};

mod context;

pub use context::SessionContext;

pub struct SessionBuilder {
    package_name: PackageName,
}

impl SessionBuilder {
    pub fn new(package_name: PackageName) -> Self {
        Self { package_name }
    }

    /// Creates a new [`Session`], builds a [`Context`] for it and runs the given closure within that context.
    pub fn enter<F, R>(self, f: F) -> R
    where
        F: FnOnce(Session) -> R,
    {
        let session = Session {
            package_name: self.package_name,
            sources: Arc::new(Sources::new()),
        };
        SessionContext::new(session.sources.clone()).enter(|_| f(session))
    }
}

/// Represents a compilation session for a single package and all the state associated with it.
pub struct Session {
    package_name: PackageName,
    sources: Arc<Sources>,
}

impl Session {
    pub fn builder(package_name: PackageName) -> SessionBuilder {
        SessionBuilder::new(package_name)
    }

    /// Creates a new [`Session`] for testing purposes with default values.
    ///
    /// This session uses the package name `__test_package` and an empty set of sources.
    pub fn for_testing() -> Self {
        Self {
            package_name: PackageName::new("__test_package"),
            sources: Arc::new(Sources::new()),
        }
    }

    /// Starts the session, setting up the session's global [`Context`], and runs the given closure within that context.
    pub fn start(self, f: impl FnOnce(Self)) {
        let sources = self.sources.clone();
        SessionContext::new(sources).enter(|_| {
            f(self);
        });
    }

    pub fn sources(&self) -> &Sources {
        &self.sources
    }

    pub fn package_name(&self) -> &PackageName {
        &self.package_name
    }
}
