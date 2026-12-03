#![cfg_attr(docsrs, feature(doc_cfg))]
//! Replace files atomically and durably, so that a crash leaves either the old or the new
//! content.
//!
//! Writing a file in place leaves it truncated or half-written if the process or the
//! system crashes midway. [`AtomicFile`] writes to a temporary file next to the
//! destination instead and, on [`commit`](AtomicFile::commit), renames it over the
//! destination. Readers see either the old or the new content, never a mix. `commit`
//! synchronizes the content before the rename and the directory after it, so the new
//! content survives a crash once `commit` returns. [`write_atomic`] does all of this for
//! content that is already in memory:
//!
//! ```
//! use std::io::Write;
//!
//! # let directory = tempfile::tempdir()?;
//! let path = directory.path().join("config.toml");
//! si_fs::write_atomic(&path, "answer = 42\n")?;
//!
//! let mut file = si_fs::AtomicFile::create(&path)?;
//! writeln!(file, "answer = 43")?;
//! file.commit()?;
//! assert_eq!(std::fs::read_to_string(&path)?, "answer = 43\n");
//! # Ok::<(), std::io::Error>(())
//! ```
//!
//! Dropping an [`AtomicFile`] without committing it removes the temporary file and leaves
//! the destination untouched. [`AtomicFile::options`] creates missing parent directories
//! below a given root and sets the mode of the new file on Unix. [`sync_dir`] makes
//! changes to the entries of a directory durable, e.g., after removing a file.
//!
//! # Guarantees and Limits
//!
//! - On Unix, the rename is atomic because the temporary file is in the destination's
//!   directory, and so on the same file system. On Windows, replacing a file is not
//!   guaranteed to be atomic, and it fails while another process has the destination
//!   open.
//! - Paths are resolved against the working directory when an [`AtomicFile`] is created,
//!   so changing the working directory before committing it does not change which file it
//!   replaces.
//! - The destination becomes a new file. It does not keep the permissions, the owner, or
//!   the hard links of the file it replaces. A symbolic link at the destination is
//!   replaced, not followed.
//! - Only Unix can synchronize directories. Elsewhere, [`sync_dir`] does nothing, and a
//!   committed rename may not survive a crash.
//! - A crash before commit leaves the temporary file behind, named `.si-fs-*.tmp`, in the
//!   destination's directory. Remove such files while no file in that directory is being
//!   written, e.g., when the application starts.
//! - All functions block. Asynchronous code should call them on a blocking thread, e.g.,
//!   with `tokio::task::spawn_blocking`.
//! - Errors are [`io::Error`]s without the path, like those of [`std::fs`]. Add the path
//!   where the error is reported. [`AtomicFile::commit`] returns a [`CommitError`], which
//!   tells whether the destination was replaced and converts into an [`io::Error`].

use std::fs::{self, File};
use std::io::{self, IoSlice, Write};
use std::path::{Component, Path, PathBuf};

use tempfile::NamedTempFile;

/// Tests the examples in the README.
#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;

/// File whose content replaces a destination atomically and durably on
/// [`commit`](AtomicFile::commit).
///
/// Writes go to a uniquely named temporary file in the destination's directory, so
/// concurrent writers never collide. Dropping the file without committing it removes the
/// temporary file and leaves the destination untouched. See the [crate documentation](crate)
/// for the guarantees.
///
/// Each write goes to the temporary file directly. For many small writes, wrap the file
/// in a [`BufWriter`](io::BufWriter) and take it back with
/// [`BufWriter::into_inner`](io::BufWriter::into_inner) to commit it.
#[derive(Debug)]
pub struct AtomicFile {
    /// Temporary file receiving the new content.
    temporary: NamedTempFile,
    /// Absolute path of the destination that the temporary file replaces on commit.
    path: PathBuf,
    /// Directories to synchronize on commit: the destination's directory and, with
    /// parents created below a root, its ancestors up to and including the root.
    directories_to_sync: Vec<PathBuf>,
}

impl AtomicFile {
    /// Start replacing the file at `path`, whose directory must exist.
    ///
    /// The new file gets the mode that [`File::create`] would give it.
    ///
    /// # Errors
    ///
    /// Fails if `path` does not name a file in a directory or if the temporary file
    /// cannot be created, e.g., because the directory does not exist.
    pub fn create(path: impl AsRef<Path>) -> io::Result<Self> {
        Self::options().create(path)
    }

    /// Options for creating an [`AtomicFile`], such as creating missing parent
    /// directories.
    pub fn options() -> AtomicFileOptions {
        AtomicFileOptions::new()
    }

    /// Absolute path of the file that this file replaces on commit.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Temporary file holding the new content.
    #[must_use]
    pub fn as_file(&self) -> &File {
        self.temporary.as_file()
    }

    /// Temporary file holding the new content, e.g., to seek in it or to set its length.
    pub fn as_file_mut(&mut self) -> &mut File {
        self.temporary.as_file_mut()
    }

    /// Replace the destination with the written content and make the change durable.
    ///
    /// # Errors
    ///
    /// Fails before replacing the destination if the content cannot be synchronized or
    /// renamed, in which case the temporary file is removed. Fails after replacing the
    /// destination if a directory cannot be synchronized, in which case the new content
    /// is in place but may not survive a crash. [`CommitError::is_replaced`] tells the
    /// two apart.
    pub fn commit(self) -> Result<(), CommitError> {
        let Self {
            mut temporary,
            path,
            directories_to_sync,
        } = self;
        let before = |error| CommitError {
            error,
            replaced: false,
        };
        temporary.flush().map_err(before)?;
        temporary.as_file().sync_all().map_err(before)?;
        temporary
            .persist(&path)
            .map_err(|error| before(error.error))?;
        directories_to_sync
            .iter()
            .try_for_each(sync_dir)
            .map_err(|error| CommitError {
                error,
                replaced: true,
            })
    }
}

impl Write for AtomicFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.temporary.write(buf)
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.temporary.write_vectored(bufs)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.temporary.flush()
    }
}

/// Error committing an [`AtomicFile`].
///
/// Converts into the underlying [`io::Error`], so that `?` works in functions returning
/// [`io::Result`].
#[derive(Debug)]
pub struct CommitError {
    /// Underlying error.
    error: io::Error,
    /// Whether the destination was replaced before the error.
    replaced: bool,
}

impl CommitError {
    /// Whether the destination was replaced before the error.
    ///
    /// If it was, the destination has the new content, which may not survive a crash.
    /// Otherwise, the destination is untouched.
    #[must_use]
    pub fn is_replaced(&self) -> bool {
        self.replaced
    }

    /// Kind of the underlying error.
    #[must_use]
    pub fn kind(&self) -> io::ErrorKind {
        self.error.kind()
    }
}

impl std::fmt::Display for CommitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.replaced {
            f.write_str("replaced the file, but unable to make the replacement durable")
        } else {
            f.write_str("unable to replace the file")
        }
    }
}

impl std::error::Error for CommitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl From<CommitError> for io::Error {
    fn from(error: CommitError) -> Self {
        error.error
    }
}

/// Options for creating an [`AtomicFile`], in the style of [`fs::OpenOptions`].
///
/// ```
/// # let directory = tempfile::tempdir()?;
/// let path = directory.path().join("state/current.json");
/// let file = si_fs::AtomicFile::options()
///     .create_parents_below(directory.path())
///     .create(&path)?;
/// file.commit()?;
/// assert!(path.exists());
/// # Ok::<(), std::io::Error>(())
/// ```
#[derive(Debug, Clone, Default)]
#[must_use]
pub struct AtomicFileOptions {
    /// Directory below which missing parent directories are created, if any.
    parents_root: Option<PathBuf>,
    /// Mode of the new file, before the umask applies.
    #[cfg(unix)]
    mode: Option<u32>,
}

impl AtomicFileOptions {
    /// Options for a file whose directory must exist and that gets the mode that
    /// [`File::create`] would give it.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create missing directories between `root` and the file's directory.
    ///
    /// `root` must be an existing directory whose own entry is already durable, and the
    /// file must be below it. The directories are created when the file is created, so
    /// they remain if the file is dropped without committing it. Commit synchronizes
    /// every directory from the file's directory up to and including `root`, so that
    /// the directories survive a crash once commit returns, including those that another
    /// file created without committing.
    ///
    /// The check that the file is below `root` compares the paths as written, and
    /// symbolic links along them are followed. Pass trusted paths that do not change
    /// while the file is written.
    pub fn create_parents_below(&mut self, root: impl AsRef<Path>) -> &mut Self {
        self.parents_root = Some(root.as_ref().to_owned());
        self
    }

    /// Set the mode of the new file, such as `0o600` for a file that only its owner may
    /// read. Like [`OpenOptionsExt::mode`](std::os::unix::fs::OpenOptionsExt::mode), the
    /// umask applies. Defaults to `0o666`, as for [`File::create`].
    #[cfg(unix)]
    pub fn mode(&mut self, mode: u32) -> &mut Self {
        self.mode = Some(mode);
        self
    }

    /// Start replacing the file at `path` with these options.
    ///
    /// # Errors
    ///
    /// Fails if `path` does not name a file, if it is not below the root for creating
    /// parent directories, if a directory cannot be created, or if the temporary file
    /// cannot be created, e.g., because the directory does not exist.
    pub fn create(&self, path: impl AsRef<Path>) -> io::Result<AtomicFile> {
        let path = path.as_ref();
        // Check the last component as written, as `Path::components` drops a trailing
        // separator or `.`, so that `file/` and `file/.` would name `file`.
        let last = path
            .as_os_str()
            .as_encoded_bytes()
            .rsplit(|byte| std::path::is_separator(char::from(*byte)))
            .next()
            .unwrap_or_default();
        if matches!(last, b"" | b"." | b"..") {
            return Err(invalid_input("path does not name a file"));
        }
        let path = std::path::absolute(path)?;
        let Some(directory) = path.parent().map(Path::to_owned) else {
            return Err(invalid_input("path does not name a file"));
        };
        let mut directories_to_sync = vec![directory.clone()];
        if let Some(root) = &self.parents_root {
            let root = std::path::absolute(root)?;
            if !fs::metadata(&root)?.is_dir() {
                return Err(invalid_input("root is not a directory"));
            }
            let below_root = directory.strip_prefix(&root).is_ok_and(|below| {
                below
                    .components()
                    .all(|c| matches!(c, Component::Normal(_)))
            });
            if !below_root {
                return Err(invalid_input("path is not below the root"));
            }
            fs::create_dir_all(&directory)?;
            directories_to_sync.extend(
                directory
                    .ancestors()
                    .skip(1)
                    .take_while(|ancestor| ancestor.starts_with(&root))
                    .map(Path::to_owned),
            );
        }
        let mut builder = tempfile::Builder::new();
        builder.prefix(".si-fs-").suffix(".tmp");
        #[cfg(unix)]
        builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(
            self.mode.unwrap_or(0o666),
        ));
        let temporary = builder.tempfile_in(&directory)?;
        Ok(AtomicFile {
            temporary,
            path,
            directories_to_sync,
        })
    }
}

/// Atomically and durably replace the content of the file at `path` with `contents`,
/// like [`fs::write`] does non-atomically.
///
/// The directory of `path` must exist. See [`AtomicFile`] for the details.
///
/// # Errors
///
/// Fails if the file cannot be created, written, or committed. The error does not tell
/// whether a failed commit replaced the file. Use [`AtomicFile::commit`] where that
/// matters.
pub fn write_atomic(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    let mut file = AtomicFile::create(path)?;
    file.write_all(contents.as_ref())?;
    Ok(file.commit()?)
}

/// Make changes to the entries of the directory at `path` durable, such as files created,
/// renamed, or removed in it.
///
/// Does nothing on platforms other than Unix, which cannot synchronize directories.
///
/// # Errors
///
/// Fails if the directory cannot be opened or synchronized.
pub fn sync_dir(path: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Error for an invalid path argument.
fn invalid_input(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{self, Write};

    use super::{AtomicFile, sync_dir, write_atomic};

    /// Verifies that a commit that fails to replace the destination says so and removes
    /// the temporary file.
    #[test]
    fn failed_replacements_are_reported() {
        let directory = tempfile::tempdir().expect("temporary directories can be created");
        let path = directory.path().join("file.txt");
        let file = AtomicFile::create(&path).expect("the file can be created");
        fs::create_dir(&path).expect("the directory can be created");
        let error = file
            .commit()
            .expect_err("a file cannot replace a directory");
        assert!(!error.is_replaced());
        assert_eq!(entries(directory.path()), ["file.txt"]);
        assert!(path.is_dir());
    }

    /// Verifies that writing creates a file and replaces its content.
    #[test]
    fn write_atomic_creates_and_replaces_files() {
        let directory = tempfile::tempdir().expect("temporary directories can be created");
        let path = directory.path().join("file.txt");
        write_atomic(&path, "first").expect("the file can be written");
        assert_eq!(fs::read_to_string(&path).expect("the file exists"), "first");
        write_atomic(&path, "second").expect("the file can be replaced");
        assert_eq!(
            fs::read_to_string(&path).expect("the file exists"),
            "second"
        );
        assert_eq!(entries(directory.path()), ["file.txt"]);
    }

    /// Verifies that dropping a file without committing it leaves the destination
    /// untouched and removes the temporary file.
    #[test]
    fn uncommitted_files_leave_the_destination_untouched() {
        let directory = tempfile::tempdir().expect("temporary directories can be created");
        let path = directory.path().join("file.txt");
        write_atomic(&path, "old").expect("the file can be written");
        let mut file = AtomicFile::create(&path).expect("the file can be created");
        file.write_all(b"new").expect("the file can be written");
        assert_eq!(entries(directory.path()).len(), 2);
        drop(file);
        assert_eq!(fs::read_to_string(&path).expect("the file exists"), "old");
        assert_eq!(entries(directory.path()), ["file.txt"]);
    }

    /// Verifies that missing parent directories are an error unless they may be created
    /// below a root, and that commit then synchronizes every directory up to the root.
    #[test]
    fn parents_are_created_below_a_root() {
        let directory = tempfile::tempdir().expect("temporary directories can be created");
        let root = directory.path();
        let path = root.join("a/b/file.txt");
        let error = AtomicFile::create(&path).expect_err("the parent does not exist");
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        let mut file = AtomicFile::options()
            .create_parents_below(root)
            .create(&path)
            .expect("the parents can be created");
        assert_eq!(
            file.directories_to_sync,
            [root.join("a/b"), root.join("a"), root.to_owned()]
        );
        file.write_all(b"content").expect("the file can be written");
        file.commit().expect("the file can be committed");
        assert_eq!(
            fs::read_to_string(&path).expect("the file exists"),
            "content"
        );
        for outside in [
            directory.path().join("../file.txt"),
            root.join("a/../../file.txt"),
        ] {
            let error = AtomicFile::options()
                .create_parents_below(root)
                .create(&outside)
                .expect_err("the path is not below the root");
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{outside:?}");
        }
    }

    /// Verifies that a missing root is an error and that nothing is created then.
    #[test]
    fn missing_roots_are_rejected() {
        let directory = tempfile::tempdir().expect("temporary directories can be created");
        let root = directory.path().join("root");
        let error = AtomicFile::options()
            .create_parents_below(&root)
            .create(root.join("a/file.txt"))
            .expect_err("the root does not exist");
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert_eq!(entries(directory.path()), Vec::<String>::new());
    }

    /// Verifies that a path ending in `.` cannot replace the file it would name without
    /// the `.`.
    #[test]
    fn paths_ending_in_a_dot_leave_files_intact() {
        let directory = tempfile::tempdir().expect("temporary directories can be created");
        let path = directory.path().join("file");
        write_atomic(&path, "content").expect("the file can be written");
        let error = write_atomic(path.join("."), "replaced").expect_err("the path names no file");
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(
            fs::read_to_string(&path).expect("the file exists"),
            "content"
        );
    }

    /// Verifies that paths that do not name a file are rejected.
    #[test]
    fn paths_without_a_file_name_are_rejected() {
        for path in ["/", ".", "..", "a/..", "file/", "file/."] {
            let error = AtomicFile::create(path).expect_err("the path names no file");
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{path}");
        }
    }

    /// Verifies that relative paths are resolved when the file is created.
    #[test]
    fn relative_paths_are_resolved_on_creation() {
        let file = AtomicFile::create("relative.txt").expect("the file can be created");
        assert!(file.path().is_absolute());
        assert!(file.path().ends_with("relative.txt"));
    }

    /// Verifies that directories can be synchronized and that missing ones are an error.
    #[test]
    fn directories_can_be_synchronized() {
        let directory = tempfile::tempdir().expect("temporary directories can be created");
        sync_dir(directory.path()).expect("the directory can be synchronized");
        if cfg!(unix) {
            assert!(sync_dir(directory.path().join("missing")).is_err());
        }
    }

    /// Verifies that new files get the mode of `File::create` unless a mode is given.
    #[cfg(unix)]
    #[test]
    fn new_files_get_the_requested_mode() {
        use std::os::unix::fs::PermissionsExt;

        let mode = |path: &std::path::Path| {
            fs::metadata(path)
                .expect("the file exists")
                .permissions()
                .mode()
                & 0o777
        };
        let directory = tempfile::tempdir().expect("temporary directories can be created");
        let reference = directory.path().join("reference");
        fs::File::create(&reference).expect("the reference file can be created");
        let default = directory.path().join("default");
        write_atomic(&default, "").expect("the file can be written");
        assert_eq!(mode(&default), mode(&reference));
        let private = directory.path().join("private");
        AtomicFile::options()
            .mode(0o600)
            .create(&private)
            .expect("the file can be created")
            .commit()
            .expect("the file can be committed");
        assert_eq!(mode(&private), 0o600);
    }

    /// Verifies that a symbolic link at the destination is replaced, not followed.
    #[cfg(unix)]
    #[test]
    fn symbolic_links_are_replaced() {
        let directory = tempfile::tempdir().expect("temporary directories can be created");
        let target = directory.path().join("target");
        fs::write(&target, "target").expect("the target can be written");
        let link = directory.path().join("link");
        std::os::unix::fs::symlink(&target, &link).expect("the link can be created");
        write_atomic(&link, "replaced").expect("the link can be replaced");
        assert!(
            !fs::symlink_metadata(&link)
                .expect("the file exists")
                .is_symlink()
        );
        assert_eq!(
            fs::read_to_string(&target).expect("the target exists"),
            "target"
        );
    }

    /// Names of the entries of `directory`, sorted.
    fn entries(directory: &std::path::Path) -> Vec<String> {
        let mut names = fs::read_dir(directory)
            .expect("the directory can be read")
            .map(|entry| {
                entry
                    .expect("the entry can be read")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect::<Vec<_>>();
        names.sort();
        names
    }
}
