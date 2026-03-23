use std::{
    collections::{HashMap, HashSet},
    fs::File,
    path::{Path, PathBuf},
    str::FromStr,
    sync::Arc,
};

use parking_lot::{Mutex, RwLock};

use crate::{
    error::{OptionExt, ResultExt},
    monovec::{Id, MonoVec},
    ErrorKind,
};

pub type OutputFileId = Id<OutputFile>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OutputKind(&'static str);

macro_rules! output_kinds {
    ($($n:ident => $v:expr),* $(,)?) => {
        impl OutputKind {
            $(
                pub const $n: OutputKind = OutputKind::new($v);
            )*

            pub const ALL: &'static [OutputKind] = &[
                $(
                    OutputKind::$n,
                )*
            ];
        }

        impl FromStr for OutputKind {
            type Err = ();

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s.to_ascii_lowercase().as_str() {
                    $(
                        $v => Ok(OutputKind::$n),
                    )*
                    _ => Err(()),
                }
            }
        }
    };
}

output_kinds! {
    AST => "ast",
    PIX => "pix",
    PIXE => "pixe",
    CRANELIFT_IR => "clif",
    LINKED => "linked",
}

impl OutputKind {
    pub const DEFAULT_KINDS: &'static [OutputKind] = &[OutputKind::LINKED];

    const fn new(name: &'static str) -> Self {
        OutputKind(name)
    }

    pub fn as_str(&self) -> &str {
        self.0
    }
}

pub struct OutputWriter {
    id: OutputFileId,
    writer: Box<dyn std::io::Write + Send>,
}

impl OutputWriter {
    /// Creates a new `OutputWriter` for the given file ID and writer.
    pub fn new(file_id: OutputFileId, writer: Box<dyn std::io::Write + Send>) -> Self {
        Self {
            id: file_id,
            writer,
        }
    }

    pub fn id(&self) -> OutputFileId {
        self.id
    }
}

impl std::fmt::Write for OutputWriter {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.writer
            .write_all(s.as_bytes())
            .map_err(|_| std::fmt::Error)
    }
}

impl std::io::Write for OutputWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.writer.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.writer.flush()
    }
}

pub enum OutputDestination {
    /// Outputs should be ignored.
    None,
    /// Outputs should be written to files.
    FileSystem(PathBuf),
    /// Outputs should be collected in memory.
    Collector(Arc<OutputCollector>),
}

impl OutputDestination {
    /// Returns the output collector if the destination is a collector.
    pub fn collector(&self) -> Option<Arc<OutputCollector>> {
        match self {
            OutputDestination::Collector(collector) => Some(collector.clone()),
            _ => None,
        }
    }

    /// Opens an output stream for the given file ID and fully-resolved path.
    pub fn open(&self, file_id: OutputFileId, path: &Path) -> crate::Result<OutputWriter> {
        let writer = match self {
            OutputDestination::None => Box::new(std::io::sink()) as Box<dyn std::io::Write + Send>,
            OutputDestination::FileSystem(base_dir) => {
                let path = base_dir.join(path);

                let parent_dir = path.parent().ok_or_wrap(
                    ErrorKind::Io,
                    Some(format!(
                        "error determining parent directory for output file: {}",
                        path.display()
                    )),
                )?;
                if !std::fs::exists(parent_dir).wrap(
                    ErrorKind::Io,
                    format!(
                        "error checking existence of parent directory for output file: {}",
                        parent_dir.display()
                    ),
                )? {
                    std::fs::create_dir_all(parent_dir).wrap(
                        ErrorKind::Io,
                        format!(
                            "error creating parent directory for output file: {}",
                            parent_dir.display()
                        ),
                    )?;
                }

                let file = File::create(&path).wrap(
                    ErrorKind::Io,
                    format!("error creating output file: {}", path.display()),
                )?;
                Box::new(file) as Box<dyn std::io::Write + Send>
            }
            OutputDestination::Collector(collector) => {
                Box::new(collector.open(file_id)) as Box<dyn std::io::Write + Send>
            }
        };
        Ok(OutputWriter {
            id: file_id,
            writer,
        })
    }
}

pub struct OutputCollector {
    /// Collected output files, and their content
    pub files: RwLock<HashMap<OutputFileId, OutputBuffer>>,
}

impl OutputCollector {
    /// Creates a new empty `OutputCollector`.
    pub fn new() -> Self {
        Self {
            files: RwLock::new(HashMap::new()),
        }
    }

    /// Opens an output buffer for the given file ID.
    pub fn open(&self, file_id: OutputFileId) -> OutputBuffer {
        let buffer = OutputBuffer(Arc::new(Mutex::new(Vec::new())));
        self.files.write().insert(file_id, buffer.clone());
        buffer
    }

    /// Takes the collected output for the given file ID, removing it from the collector.
    pub fn take(&self, file_id: OutputFileId) -> Option<Vec<u8>> {
        self.files
            .write()
            .remove(&file_id)
            .map(|buf| buf.into_inner())
    }
}

/// An in-memory output buffer.
#[derive(Clone, Debug)]
pub struct OutputBuffer(Arc<Mutex<Vec<u8>>>);

impl OutputBuffer {
    /// Consumes the buffer and returns its contents as a `Vec<u8>`.
    pub fn into_inner(self) -> Vec<u8> {
        Arc::into_inner(self.0)
            .expect("multiple references to OutputBuffer exist")
            .into_inner()
    }
}

impl std::io::Write for OutputBuffer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut inner = self.0.lock();
        inner.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Manages the outputs of the code generation process.
pub struct Outputs {
    /// The base name of the output.
    ///
    /// This is usually the name of the package being compiled.
    pub name: String,

    /// The kinds of outputs that are enabled.
    pub enabled_kinds: HashSet<OutputKind>,

    /// The output destination where files are stored.
    pub dest: OutputDestination,

    /// Files generated during code generation
    pub files: RwLock<MonoVec<OutputFile>>,
}

impl Outputs {
    /// Creates a new `Outputs` instance with the given name and output directory.
    pub fn new(
        name: String,
        enabled_kinds: impl Iterator<Item = OutputKind>,
        dest: OutputDestination,
    ) -> Self {
        Self {
            name,
            dest,
            enabled_kinds: enabled_kinds.collect(),
            files: RwLock::new(MonoVec::new()),
        }
    }

    /// Returns whether the given output kind is enabled.
    pub fn enabled(&self, kind: OutputKind) -> bool {
        self.enabled_kinds.contains(&kind)
    }

    /// Creates a new output file with the given relative path and returns its ID.
    pub fn create(&self, relative_path: PathBuf) -> crate::Result<OutputWriter> {
        let file = OutputFile {
            path: relative_path.clone(),
        };
        let mut files = self.files.write();
        let file_id = files.push(file);
        self.dest.open(file_id, &relative_path)
    }

    /// Helper to create an output file using the output name and given extension.
    pub fn create_with_extension(&self, ext: &str) -> crate::Result<OutputWriter> {
        let filename = format!("{}.{}", self.name, ext);
        self.create(PathBuf::from(filename))
    }

    /// Get the full filesystem path for a relative path.
    ///
    /// Returns None if the destination is not a filesystem destination.
    pub fn get_path(&self, relative_path: &Path) -> Option<PathBuf> {
        match &self.dest {
            OutputDestination::FileSystem(base_dir) => Some(base_dir.join(relative_path)),
            _ => None,
        }
    }
}

pub struct OutputFile {
    /// The path of the output file.
    ///
    /// This is a relative path from the output directory.
    pub path: PathBuf,
}
