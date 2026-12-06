//! Error type of the crate.

/// Everything that can go wrong in `procedura-core`.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The generator could not produce an element tree from the recipe.
    #[error("generation failed: {0}")]
    Generation(String),
    /// A command referred to an edit index that does not exist.
    #[error("edit index {index} out of range (have {len} edits)")]
    EditIndex {
        /// Requested index.
        index: usize,
        /// Current number of edits.
        len: usize,
    },
    /// The document file could not be parsed.
    #[error("cannot parse document")]
    Parse(#[source] ron::error::SpannedError),
    /// The document could not be written.
    #[error("cannot serialize document")]
    Serialize(#[source] ron::Error),
    /// The document file was written by a newer version of the application.
    #[error("document format version {found} is newer than supported version {supported}")]
    UnsupportedVersion {
        /// Version found in the file.
        found: u32,
        /// Highest version this build reads.
        supported: u32,
    },
}

/// Result alias for this crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;
