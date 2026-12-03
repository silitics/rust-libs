# si-fs

Replace files atomically and durably, so that a crash leaves either the old or the new
content.

`AtomicFile` writes to a temporary file next to the destination and renames it over the
destination on commit. It synchronizes the content before the rename and the directory
after it, so the new content survives a crash once `commit` returns. Dropping it without
committing leaves the destination untouched:

```rust
use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("config.toml");
    si_fs::write_atomic(&path, "answer = 42\n")?;

    let mut file = si_fs::AtomicFile::options().mode(0o600).create(&path)?;
    writeln!(file, "answer = 43")?;
    file.commit()?;
    Ok(())
}
```

These guarantees hold on Unix. Windows cannot synchronize directories and does not
guarantee that replacing a file is atomic. The [documentation](https://docs.rs/si-fs)
describes the guarantees and their limits.

## License

Licensed under either of Apache License, Version 2.0 or MIT license at your option.
