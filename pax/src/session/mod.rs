use std::{path::PathBuf, sync::Arc};

use crate::{
    output::{OutputCollector, OutputDestination, OutputKind, Outputs},
    package::PackageName,
    Sources,
};

mod context;

pub use context::SessionContext;

pub struct SessionBuilder {
    package_name: PackageName,
    output_dir: PathBuf,
    enabled_output_kinds: Option<Vec<OutputKind>>,
    runtime_lib: Option<PathBuf>,
}

impl SessionBuilder {
    pub fn new(package_name: PackageName, output_dir: PathBuf) -> Self {
        Self {
            package_name,
            output_dir,
            enabled_output_kinds: None,
            runtime_lib: None,
        }
    }

    /// Specifies the kinds of outputs to be generated during the session.
    pub fn with_outputs(&mut self, kinds: impl IntoIterator<Item = OutputKind>) {
        self.enabled_output_kinds = Some(kinds.into_iter().collect());
    }

    /// Specifies the path to the runtime library.
    pub fn with_runtime_lib(&mut self, runtime_lib: PathBuf) {
        self.runtime_lib = Some(runtime_lib);
    }

    /// Creates a new [`Session`], builds a [`Context`] for it and runs the given closure within that context.
    pub fn enter<F, R>(self, f: F) -> R
    where
        F: FnOnce(Session) -> R,
    {
        let output_name = self.package_name.as_str().to_string();
        let session = Session {
            package_name: self.package_name,
            sources: Arc::new(Sources::new()),
            outputs: Outputs::new(
                output_name,
                self.enabled_output_kinds
                    .unwrap_or_else(|| OutputKind::DEFAULT_KINDS.iter().copied().collect())
                    .into_iter(),
                OutputDestination::FileSystem(self.output_dir),
            ),
            runtime_lib: self.runtime_lib,
        };
        SessionContext::new(session.sources.clone()).enter(|_| f(session))
    }
}

/// Represents a compilation session for a single package and all the state associated with it.
pub struct Session {
    package_name: PackageName,
    sources: Arc<Sources>,
    outputs: Outputs,
    runtime_lib: Option<PathBuf>,
}

impl Session {
    pub fn builder(
        package_name: impl Into<PackageName>,
        output_dir: impl Into<PathBuf>,
    ) -> SessionBuilder {
        SessionBuilder::new(package_name.into(), output_dir.into())
    }

    /// Creates a new [`Session`] for testing purposes with default values.
    ///
    /// This session uses the package name `__test_package` and an empty set of sources.
    pub fn for_testing(enabled_output_kinds: Option<Vec<OutputKind>>) -> Self {
        let dest = if enabled_output_kinds.is_some() {
            OutputDestination::Collector(Arc::new(OutputCollector::new()))
        } else {
            OutputDestination::None
        };
        Self {
            package_name: PackageName::new("__test_package"),
            sources: Arc::new(Sources::new()),
            outputs: Outputs::new(
                "__test_package".to_string(),
                enabled_output_kinds
                    .unwrap_or_else(|| OutputKind::DEFAULT_KINDS.iter().copied().collect())
                    .into_iter(),
                dest,
            ),
            runtime_lib: None,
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

    pub fn outputs(&self) -> &Outputs {
        &self.outputs
    }

    pub fn runtime_lib(&self) -> Option<&PathBuf> {
        self.runtime_lib.as_ref()
    }
}
