//! PrivaClean core: find and remove hidden metadata in photos and documents, offline.

mod detect;
pub mod exif;
pub mod geo;
mod model;

pub use detect::detect;
pub use model::{Category, Error, Field, Format, Report, Result, Scan, Warning};
