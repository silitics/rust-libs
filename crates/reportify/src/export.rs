//! Machine-readable export of a [`Report`](crate::Report), with redaction.

use crate::annotation::Annotation;
use crate::erased::{AnyReport, MAX_NESTING, MAX_SOURCES};
use crate::value::{Value, Visibility};

/// Options controlling machine export.
///
/// `#[non_exhaustive]`, so a new option can be added later without breaking existing
/// callers. Build one with [`ExportOptions::new`] and the `with_*` methods rather than a
/// struct literal:
///
/// ```
/// use reportify::export::ExportOptions;
///
/// let options = ExportOptions::new().with_sensitive().with_secrets();
/// assert!(options.include_sensitive);
/// assert!(options.include_secrets);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
// Four independent, orthogonal opt-in toggles, each redacted/excluded by default; not a
// state machine, so a bitflag or enum encoding would only obscure the `with_*` builder.
#[allow(clippy::struct_excessive_bools)]
pub struct ExportOptions {
    /// Include sensitive fields.
    pub include_sensitive: bool,
    /// Include secret fields.
    pub include_secrets: bool,
    /// Include the captured backtrace, if any.
    pub include_backtrace: bool,
    /// Include the captured span trace, if any.
    pub include_spantrace: bool,
}

impl ExportOptions {
    /// Start building export options with nothing beyond public fields included.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Include sensitive fields in the export.
    #[must_use]
    pub fn with_sensitive(mut self) -> Self {
        self.include_sensitive = true;
        self
    }

    /// Include secret fields in the export.
    #[must_use]
    pub fn with_secrets(mut self) -> Self {
        self.include_secrets = true;
        self
    }

    /// Include the captured backtrace, if any, in the export.
    #[must_use]
    pub fn with_backtrace(mut self) -> Self {
        self.include_backtrace = true;
        self
    }

    /// Include the captured span trace, if any, in the export.
    #[must_use]
    pub fn with_spantrace(mut self) -> Self {
        self.include_spantrace = true;
        self
    }

    fn includes(self, visibility: Visibility) -> bool {
        match visibility {
            Visibility::Public => true,
            Visibility::Sensitive => self.include_sensitive,
            Visibility::Secret => self.include_secrets,
        }
    }
}

/// An exported annotation: part of the narrative, or a suggestion.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "kind", content = "text"))]
#[non_exhaustive]
pub enum ExportedAnnotation {
    /// Part of the causal narrative.
    Message(String),
    /// Forward-looking, actionable advice.
    Suggestion(String),
}

/// An exported, possibly redacted, field.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[non_exhaustive]
pub struct ExportedField {
    /// Field key.
    pub key: String,
    /// Field value, absent when redacted.
    pub value: Option<Value>,
    /// Field visibility.
    pub visibility: Visibility,
    /// Whether the value was redacted.
    pub redacted: bool,
}

/// One frame of an exported backtrace, unfiltered: includes reportify's own frames and
/// the runtime's startup frames, unlike the frame-skipped text
/// [`Report::render`](crate::Report::render) produces. Requires the `backtrace` feature;
/// see [`ExportedReport::backtrace`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[non_exhaustive]
pub struct ExportedFrame {
    /// The symbol name, demangled, if resolved.
    pub symbol: Option<String>,
    /// The source file, if resolved.
    pub file: Option<String>,
    /// The source line, if resolved.
    pub line: Option<u32>,
    /// The source column, if resolved.
    pub column: Option<u32>,
    /// The instruction address. Only meaningful within the process that captured it,
    /// e.g., for correlating with a symbol server; not stable across runs or builds.
    pub address: Option<u64>,
}

/// One span of an exported span trace: which `tracing` span was active, and where it was
/// entered.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[non_exhaustive]
pub struct ExportedSpan {
    /// The span's name.
    pub name: String,
    /// The span's target, usually the module path it was created in.
    pub target: String,
    /// The source file the span was created in, if known.
    pub file: Option<String>,
    /// The source line the span was created at, if known.
    pub line: Option<u32>,
    /// The span's recorded fields, formatted as text: `tracing`'s own instrumentation
    /// records field values as formatted text, not structured data, so this is as
    /// structured as a span's fields can get without a custom subscriber.
    pub fields: String,
}

/// A machine-readable report, mirroring a [`Report`](crate::Report)'s cause and factors.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[non_exhaustive]
pub struct ExportedReport {
    /// Error type name, from [`Error::type_name`](crate::Error::type_name).
    ///
    /// By default, this is [`std::any::type_name`], whose output may change between
    /// compiler versions. Use it for diagnostics only, and key on
    /// [`error_code`](Self::error_code) instead.
    pub error_type: String,
    /// Code set on the report, or else the error's own code.
    pub error_code: Option<String>,
    /// The line a rendered report starts with: the most recent
    /// [`Message`](crate::Message) annotation, or else the error's own message, or else
    /// the error type name.
    pub headline: String,
    /// The error's own message, if it has one. `Whatever` types never carry their own
    /// message; their description is the headline.
    pub error_message: Option<String>,
    /// Messages of the chain of standard errors below the error, from
    /// [`Error::source_error`](crate::Error::source_error), outermost first.
    ///
    /// At most 64 sources are followed along a chain, counting through erased reports
    /// reached as sources, as a chain can be cyclic.
    pub sources: Vec<String>,
    /// Whether the chain has more sources than [`ExportedReport::sources`] holds.
    pub sources_truncated: bool,
    /// The report's narrative.
    pub annotations: Vec<ExportedAnnotation>,
    /// Structured fields, redacted according to the requested [`ExportOptions`].
    pub fields: Vec<ExportedField>,
    /// Captured backtrace, as unfiltered frames, if requested through
    /// [`ExportOptions::include_backtrace`] and actually captured. Requires the
    /// `backtrace` feature; without it, always `None`.
    pub backtrace: Option<Vec<ExportedFrame>>,
    /// Captured span trace, as a list of spans, if requested through
    /// [`ExportOptions::include_spantrace`] and actually captured. Requires the
    /// `spantrace` feature; without it, always `None`.
    pub spantrace: Option<Vec<ExportedSpan>>,
    /// The report this report was escalated from, if any, recursively exported.
    ///
    /// Without one, this is an erased report found as the error or among its sources,
    /// e.g., after a round trip through a standard error. With one, an erased report
    /// among the sources appears in [`ExportedReport::sources`] as its headline.
    pub cause: Option<Box<ExportedReport>>,
    /// Independent, contributing factors attached to this report, recursively exported.
    pub factors: Vec<ExportedReport>,
    /// Whether the cause and factors were omitted because the report is nested in 256
    /// others, so that a long chain cannot overflow the stack.
    pub nested_omitted: bool,
}

pub(crate) fn build(node: &dyn AnyReport, options: ExportOptions) -> ExportedReport {
    build_at(node, options, 0, 0)
}

/// Export `node`, nested in `nesting` reports and reached by following `depth` sources
/// of standard errors.
///
/// `depth` counts along the whole path from the root, across erased reports reached as
/// sources and their causes and factors, so a cycle through them is bounded too, and so
/// are sources that lead to reports whose causes lead to further sources.
fn build_at(
    node: &dyn AnyReport,
    options: ExportOptions,
    depth: usize,
    nesting: usize,
) -> ExportedReport {
    let nested_omitted = nesting >= MAX_NESTING;
    let context = node.context();
    let erased_error = node.error_as_erased();
    let mut sources = Vec::new();
    let mut sources_truncated = false;
    let mut source_report = None;
    if erased_error.is_none() {
        let mut followed = depth;
        let mut source = node.error_source();
        while let Some(error) = source {
            followed += 1;
            if followed > MAX_SOURCES {
                sources_truncated = true;
                break;
            }
            // An erased report among the sources continues the chain as a report. With a
            // cause, the report has no place for it, so export its message as a source.
            if let Some(erased) = crate::erased::as_erased(error)
                && context.cause().is_none()
            {
                source_report = Some((erased, followed));
                break;
            }
            sources.push(error.to_string());
            source = error.source();
        }
    }
    let cause = match (context.cause(), erased_error, source_report) {
        _ if nested_omitted => None,
        (Some(cause), _, _) => Some(build_at(cause.node(), options, depth, nesting + 1)),
        (None, Some(erased), _) => Some(build_at(erased.node(), options, depth, nesting + 1)),
        (None, None, Some((erased, followed))) => {
            Some(build_at(erased.node(), options, followed, nesting + 1))
        }
        (None, None, None) => None,
    };
    ExportedReport {
        error_type: node.error_type_name().to_owned(),
        error_code: node.error_code().map(str::to_owned),
        headline: node.headline(),
        error_message: node.error_message().map(ToString::to_string),
        sources,
        sources_truncated,
        annotations: context
            .annotations()
            .iter()
            .map(|annotation| match annotation {
                Annotation::Message { text, .. } => ExportedAnnotation::Message(text.clone()),
                Annotation::Suggestion { text, .. } => ExportedAnnotation::Suggestion(text.clone()),
            })
            .collect(),
        fields: context
            .fields()
            .iter()
            .map(|field| {
                let include = options.includes(field.visibility);
                ExportedField {
                    key: field.key.clone(),
                    value: include.then(|| field.value.clone()),
                    visibility: field.visibility,
                    redacted: !include,
                }
            })
            .collect(),
        #[cfg(feature = "backtrace")]
        backtrace: (options.include_backtrace && context.has_backtrace())
            .then(|| context.backtrace().export_frames()),
        #[cfg(not(feature = "backtrace"))]
        backtrace: None,
        #[cfg(feature = "spantrace")]
        spantrace: (options.include_spantrace && context.has_spantrace()).then(|| {
            let mut spans = Vec::new();
            context.spantrace().with_spans(|metadata, fields| {
                spans.push(ExportedSpan {
                    name: metadata.name().to_owned(),
                    target: metadata.target().to_owned(),
                    file: metadata.file().map(str::to_owned),
                    line: metadata.line(),
                    fields: fields.to_owned(),
                });
                true
            });
            spans
        }),
        #[cfg(not(feature = "spantrace"))]
        spantrace: None,
        // An erased report as the error or among the sources is the report it came from,
        // so export it as the cause unless the report has one of its own.
        cause: cause.map(Box::new),
        factors: if nested_omitted {
            Vec::new()
        } else {
            context
                .factors()
                .iter()
                .map(|factor| build_at(factor.node(), options, depth, nesting + 1))
                .collect()
        },
        nested_omitted: nested_omitted
            && (context.cause().is_some()
                || erased_error.is_some()
                || source_report.is_some()
                || !context.factors().is_empty()),
    }
}
