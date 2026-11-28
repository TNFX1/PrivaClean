use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Jpeg,
    Png,
    Webp,
    Pdf,
    Docx,
    Xlsx,
    Pptx,
    Video,
    Heic,
    Unknown,
}

impl Format {
    pub fn is_supported(self) -> bool {
        !matches!(self, Format::Video | Format::Heic | Format::Unknown)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Location,
    Device,
    Time,
    People,
    Software,
    Other,
}

/// One piece of hidden data. `key` is a stable English id (`"gps"`, `"author"`); the UI translates it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub category: Category,
    pub key: String,
    pub value: String,
}

impl Field {
    pub fn new(category: Category, key: impl Into<String>, value: impl Into<String>) -> Self {
        Field { category, key: key.into(), value: value.into() }
    }
}

/// Things we report but deliberately leave in place (they are document content).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Warning {
    OfficeComments,
    TrackedChanges,
    HiddenSheets,
    PdfEmbeddedImages,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    pub fields: Vec<Field>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub format: Format,
    pub before: Scan,
    pub after: Option<Scan>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("malformed file: {0}")]
    Malformed(String),
    #[error("the file is password-protected")]
    Locked,
    #[error("the file is too large")]
    TooLarge,
    #[error("{0:?} files are not supported yet")]
    Unsupported(Format),
    #[error("{0} already exists")]
    Exists(PathBuf),
}

pub type Result<T> = std::result::Result<T, Error>;
