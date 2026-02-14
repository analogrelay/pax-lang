use std::borrow::Cow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// An I/O error occurred
    Io,
    /// There was an error with one of the input files
    Input,
    /// A parsing error occurred
    Parser,
    /// A code generation error occurred
    Codegen,
    /// A serialization error occurred
    Serialization,
}

impl std::fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErrorKind::Io => write!(f, "i/o error"),
            ErrorKind::Input => write!(f, "input error"),
            ErrorKind::Parser => write!(f, "parse error"),
            ErrorKind::Codegen => write!(f, "code generation error"),
            ErrorKind::Serialization => write!(f, "serialization error"),
        }
    }
}

impl ErrorKind {
    pub fn with_cause<E>(self, cause: E) -> Error
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Error {
            kind: self,
            cause: Some(Box::new(cause)),
            detail: None,
        }
    }

    pub fn with_detail<S>(self, detail: S) -> Error
    where
        S: Into<Cow<'static, str>>,
    {
        Error {
            kind: self,
            cause: None,
            detail: Some(detail.into()),
        }
    }
}

pub struct Error {
    kind: ErrorKind,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
    detail: Option<Cow<'static, str>>,
}

impl Error {
    pub fn with_cause<E>(mut self, cause: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        self.cause = Some(Box::new(cause));
        self
    }

    pub fn with_detail<S>(mut self, detail: S) -> Self
    where
        S: Into<Cow<'static, str>>,
    {
        self.detail = Some(detail.into());
        self
    }
}

impl std::fmt::Debug for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Error: {:?}", self.kind)?;
        if let Some(detail) = &self.detail {
            write!(f, " - {}", detail)?;
        }
        if let Some(cause) = &self.cause {
            write!(f, "\nCaused by: {:?}", cause)?;
        }
        Ok(())
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Error: {}", self.kind,)?;
        if let Some(detail) = &self.detail {
            write!(f, " - {}", detail)?;
        }
        if let Some(cause) = &self.cause {
            write!(f, "\nCaused by: {}", cause)?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {
    fn cause(&self) -> Option<&dyn std::error::Error> {
        self.cause
            .as_ref()
            .map(|c| c.as_ref() as &dyn std::error::Error)
    }
}

/// A specialized Result type for Pax operations
pub type Result<T> = std::result::Result<T, Error>;

pub trait ResultExt<T> {
    fn with_kind(self, kind: ErrorKind) -> Result<T>;
    fn wrap(self, kind: ErrorKind, detail: impl Into<Cow<'static, str>>) -> Result<T>;
}

impl<T, E: std::error::Error + Send + Sync + 'static> ResultExt<T> for std::result::Result<T, E> {
    fn with_kind(self, kind: ErrorKind) -> Result<T> {
        self.map_err(|e| kind.with_cause(e))
    }

    fn wrap(self, kind: ErrorKind, detail: impl Into<Cow<'static, str>>) -> Result<T> {
        self.map_err(|e| kind.with_cause(e).with_detail(detail.into()))
    }
}

pub trait OptionExt<T> {
    fn ok_or_wrap(self, kind: ErrorKind, detail: Option<impl Into<Cow<'static, str>>>)
        -> Result<T>;
}

impl<T> OptionExt<T> for Option<T> {
    fn ok_or_wrap(
        self,
        kind: ErrorKind,
        detail: Option<impl Into<Cow<'static, str>>>,
    ) -> Result<T> {
        match self {
            Some(value) => Ok(value),
            None => {
                let mut error = Error {
                    kind,
                    cause: None,
                    detail: None,
                };
                if let Some(d) = detail {
                    error = error.with_detail(d);
                }
                Err(error)
            }
        }
    }
}
