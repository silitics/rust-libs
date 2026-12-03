//! A captured backtrace, rendered with reportify's own frames skipped.
//!
//! Frame-skipping needs per-frame symbol access that `std::backtrace::Backtrace` does not
//! expose on stable Rust, so a capture goes through the `backtrace` crate instead, behind
//! the `backtrace` feature (enabled by default). Without it, a capture falls back to
//! `std::backtrace::Backtrace` and renders unfiltered.

use std::fmt;
#[cfg(feature = "backtrace")]
use std::fmt::Write as _;

#[cfg(all(feature = "backtrace", feature = "color"))]
use crate::render::styled;
use crate::render::{ColorMode, escape_controls};

/// A captured backtrace. See [`Context::backtrace`](crate::Context::backtrace).
pub struct Backtrace(Repr);

/// Frames are captured unresolved, which is cheap, and resolved when the backtrace is
/// first rendered or exported, behind a mutex so that this happens through `&self`.
#[cfg(feature = "backtrace")]
type Repr = Option<std::sync::Mutex<backtrace::Backtrace>>;
#[cfg(not(feature = "backtrace"))]
type Repr = std::backtrace::Backtrace;

impl Backtrace {
    /// Capture a backtrace if backtraces are enabled, without resolving its symbols.
    #[cfg(feature = "backtrace")]
    pub(crate) fn capture() -> Self {
        if enabled() {
            Self::force_capture()
        } else {
            Self(None)
        }
    }

    #[cfg(not(feature = "backtrace"))]
    pub(crate) fn capture() -> Self {
        Self(std::backtrace::Backtrace::capture())
    }

    /// A backtrace that was not captured.
    #[cfg(feature = "backtrace")]
    pub(crate) fn disabled() -> Self {
        Self(None)
    }

    /// A backtrace that was not captured.
    #[cfg(not(feature = "backtrace"))]
    pub(crate) fn disabled() -> Self {
        Self(std::backtrace::Backtrace::disabled())
    }

    /// Capture a backtrace, without resolving its symbols.
    #[cfg(feature = "backtrace")]
    pub(crate) fn force_capture() -> Self {
        Self(Some(std::sync::Mutex::new(
            backtrace::Backtrace::new_unresolved(),
        )))
    }

    /// The captured backtrace with its symbols resolved, if any.
    #[cfg(feature = "backtrace")]
    fn resolved(&self) -> Option<std::sync::MutexGuard<'_, backtrace::Backtrace>> {
        let mut backtrace = self
            .0
            .as_ref()?
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        backtrace.resolve();
        Some(backtrace)
    }

    #[cfg(not(feature = "backtrace"))]
    pub(crate) fn force_capture() -> Self {
        Self(std::backtrace::Backtrace::force_capture())
    }

    /// Whether a backtrace was actually captured (`RUST_BACKTRACE=1`, or forced).
    #[cfg(feature = "backtrace")]
    #[must_use]
    pub fn is_captured(&self) -> bool {
        self.0.is_some()
    }

    /// Whether a backtrace was actually captured (`RUST_BACKTRACE=1`, or forced).
    #[cfg(not(feature = "backtrace"))]
    #[must_use]
    pub fn is_captured(&self) -> bool {
        matches!(self.0.status(), std::backtrace::BacktraceStatus::Captured)
    }

    /// Render this backtrace: with the `backtrace` feature, reportify's own frames and
    /// the runtime's startup frames are skipped; without it, the capture renders
    /// unfiltered.
    #[cfg(feature = "backtrace")]
    pub(crate) fn write(&self, out: &mut String, color: ColorMode) -> fmt::Result {
        render_skipped(out, self.resolved().as_deref(), color)
    }

    /// Render this backtrace: with the `backtrace` feature, reportify's own frames and
    /// the runtime's startup frames are skipped; without it, the capture renders
    /// unfiltered.
    #[cfg(not(feature = "backtrace"))]
    pub(crate) fn write(&self, out: &mut String, _color: ColorMode) -> fmt::Result {
        use std::fmt::Write as _;
        writeln!(out, "{}", escape_controls(&self.0.to_string()))
    }

    /// Every captured frame, unfiltered, unlike [`Backtrace::write`]'s frame-skipped
    /// text: includes reportify's own frames and the runtime's startup frames, for a
    /// machine consumer that wants to do its own filtering.
    #[cfg(feature = "backtrace")]
    pub(crate) fn export_frames(&self) -> Vec<crate::export::ExportedFrame> {
        use crate::export::ExportedFrame;

        let Some(backtrace) = self.resolved() else {
            return Vec::new();
        };

        let mut exported = Vec::new();
        for frame in backtrace.frames() {
            let symbols = frame.symbols();
            if symbols.is_empty() {
                exported.push(ExportedFrame {
                    symbol: None,
                    file: None,
                    line: None,
                    column: None,
                    address: Some(frame.ip() as usize as u64),
                });
            } else {
                for symbol in symbols {
                    exported.push(ExportedFrame {
                        symbol: symbol.name().map(|name| format!("{name:#}")),
                        file: symbol
                            .filename()
                            .map(|file| file.to_string_lossy().into_owned()),
                        line: symbol.lineno(),
                        column: symbol.colno(),
                        address: symbol.addr().map(|addr| addr as usize as u64),
                    });
                }
            }
        }
        exported
    }
}

impl fmt::Debug for Backtrace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Backtrace")
            .field(&self.is_captured())
            .finish()
    }
}

/// Whether backtrace capturing is enabled, mirroring the standard library's own
/// `RUST_LIB_BACKTRACE`/`RUST_BACKTRACE` check. Cached, since querying the environment on
/// every capture would be slow.
#[cfg(feature = "backtrace")]
fn enabled() -> bool {
    use std::sync::atomic::{AtomicU8, Ordering};

    static ENABLED: AtomicU8 = AtomicU8::new(0);
    match ENABLED.load(Ordering::Relaxed) {
        0 => {}
        1 => return false,
        _ => return true,
    }
    let enabled = match std::env::var("RUST_LIB_BACKTRACE") {
        Ok(value) => value != "0",
        Err(_) => match std::env::var("RUST_BACKTRACE") {
            Ok(value) => value != "0",
            Err(_) => false,
        },
    };
    ENABLED.store(u8::from(enabled) + 1, Ordering::Relaxed);
    enabled
}

/// Which frames of a raw capture belong to reportify's own machinery versus the caller's
/// code, tracked while walking frames innermost-first.
#[cfg(feature = "backtrace")]
#[derive(Clone, Copy)]
enum Segment {
    /// Frames captured before we have seen any reportify frame at all, e.g., the
    /// `backtrace` crate's own capture machinery. Always skipped.
    Init,
    /// reportify's own frames: `Backtrace::capture`, `Context::capture`, `Report::new`,
    /// and so on. Skipped, with a marker for how many were.
    Reportify,
    /// The caller's frames, printed in full until the runtime's startup frames are
    /// reached.
    User,
}

#[cfg(feature = "backtrace")]
fn render_skipped(
    out: &mut String,
    backtrace: Option<&backtrace::Backtrace>,
    color: ColorMode,
) -> fmt::Result {
    let Some(backtrace) = backtrace else {
        return writeln!(out, "<no backtrace>");
    };

    let frames = backtrace.frames();
    // Inlining can remove reportify's frames, so skip frames only if there are some.
    let has_reportify_frames = frames.iter().any(|frame| {
        frame.symbols().iter().any(|symbol| {
            symbol
                .name()
                .is_some_and(|name| is_reportify(&name.to_string()))
        })
    });
    let mut segment = if has_reportify_frames {
        Segment::Init
    } else {
        Segment::User
    };
    'frame: for (frame_idx, frame) in frames.iter().enumerate() {
        let symbols = frame.symbols();
        for symbol in symbols {
            let Some(name) = symbol.name() else {
                continue;
            };
            let name = name.to_string();
            match segment {
                Segment::Init => {
                    if is_reportify(&name) {
                        segment = Segment::Reportify;
                    }
                    continue 'frame;
                }
                Segment::Reportify => {
                    if is_reportify(&name) || is_panic_machinery(&name) {
                        continue 'frame;
                    }
                    segment = Segment::User;
                    writeln!(
                        out,
                        "   ⋮  skipped {} frames\n",
                        frame_idx.saturating_sub(1)
                    )?;
                }
                Segment::User => {
                    if name.starts_with("std::sys::backtrace::__rust_begin_short_backtrace") {
                        writeln!(out, "\n   ⋮  skipped {} frames", frames.len() - frame_idx)?;
                        break 'frame;
                    }
                }
            }
        }

        if symbols.is_empty() {
            writeln!(out, "{frame_idx:>4}: {:?}", frame.ip())?;
        } else {
            for (symbol_idx, symbol) in symbols.iter().enumerate() {
                if symbol_idx == 0 {
                    write!(out, "{frame_idx:>4}:")?;
                } else {
                    write!(out, "     ")?;
                }
                if let Some(name) = symbol.name() {
                    let name = format!("{name:#}");
                    write!(out, " {}", style_symbol(color, &escape_controls(&name)))?;
                }
                if let Some(addr) = symbol.addr() {
                    write!(out, " {}", style_address(color, &format!("({addr:?})")))?;
                }
                if let Some(file) = symbol.filename() {
                    write!(
                        out,
                        "\n      at {}",
                        escape_controls(&file.to_string_lossy())
                    )?;
                    if let Some(line) = symbol.lineno() {
                        write!(out, ":{line}")?;
                        if let Some(column) = symbol.colno() {
                            write!(out, ":{column}")?;
                        }
                    }
                }
                writeln!(out)?;
            }
        }
    }
    Ok(())
}

/// Whether a symbol names a path in reportify, e.g., `reportify::Report::new` or
/// `<reportify[1a2b3c]::Report<E>>::new`, but not a path in a crate whose name only
/// contains `reportify` or in a module named `reportify`.
#[cfg(feature = "backtrace")]
fn is_reportify(name: &str) -> bool {
    name.match_indices("reportify").any(|(index, _)| {
        let before = name[..index].chars().next_back();
        let after = name[index + "reportify".len()..].chars().next();
        // A path starting with `reportify`, not a module of that name in another crate.
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == ':')
            && matches!(after, Some(':' | '['))
    })
}

/// Whether a frame belongs to Rust's own panic machinery rather than to reportify or the
/// caller: the frames between a panic hook and the code that actually panicked, e.g., for
/// [`install_pretty_panic_hook`](crate::install_pretty_panic_hook), which captures a
/// backtrace from directly inside the hook. Skipped the same way reportify's own frames
/// are, since they carry no more information than "a panic happened here."
///
/// Matches on the distinctive tail of each symbol, not a `std::`/`core::`-prefixed path:
/// with v0 mangling, a crate's disambiguator hash sometimes lands *inside* the path
/// (`std[2b826ac..]::panicking::panic_fmt` rather than `std::panicking::panic_fmt`),
/// so anchoring on the crate name itself misses these frames entirely (confirmed by
/// dumping raw symbol names from a real captured backtrace, not by inspection alone).
#[cfg(feature = "backtrace")]
fn is_panic_machinery(name: &str) -> bool {
    name.contains("panicking::")
        || name.contains("rust_begin_unwind")
        || name.contains("__rust_end_short_backtrace")
        || name.contains("PanicHookInfo")
}

#[cfg(all(feature = "backtrace", feature = "color"))]
fn style_symbol(color: ColorMode, text: &str) -> String {
    styled(console::style(text).cyan(), color).to_string()
}

#[cfg(all(feature = "backtrace", not(feature = "color")))]
fn style_symbol(_color: ColorMode, text: &str) -> String {
    text.to_owned()
}

#[cfg(all(feature = "backtrace", feature = "color"))]
fn style_address(color: ColorMode, text: &str) -> String {
    styled(console::style(text).dim(), color).to_string()
}

#[cfg(all(feature = "backtrace", not(feature = "color")))]
fn style_address(_color: ColorMode, text: &str) -> String {
    text.to_owned()
}
