//! Structured values and fields attached to reports.

use std::fmt::Display;
use std::path::{Path, PathBuf};

/// Visibility of a structured field, controlling whether
/// [`Report::export`](crate::Report::export) includes its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum Visibility {
    /// The field can be rendered and exported by default.
    Public,
    /// The field may contain sensitive data and should be opt-in for export.
    Sensitive,
    /// The field contains secret data and should normally never be exported.
    Secret,
}

impl Display for Visibility {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Public => f.write_str("public"),
            Self::Sensitive => f.write_str("sensitive"),
            Self::Secret => f.write_str("secret"),
        }
    }
}

/// Structured value attached to a report field.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
#[non_exhaustive]
pub enum Value {
    /// String value.
    String(String),
    /// Boolean value.
    Bool(bool),
    /// Signed integer value.
    Signed(i64),
    /// Unsigned integer value.
    Unsigned(u64),
    /// Floating point value.
    ///
    /// With the `serde` feature, non-finite values serialize as the strings `"NaN"`,
    /// `"inf"`, and `"-inf"`, as JSON has no numbers for them.
    Float(#[cfg_attr(feature = "serde", serde(with = "float_serde"))] f64),
}

impl Value {
    /// Create a string value from a displayable value.
    #[must_use]
    pub fn display(value: impl Display) -> Self {
        Self::String(value.to_string())
    }
}

impl Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::String(value) => f.write_str(value),
            Self::Bool(value) => write!(f, "{value}"),
            Self::Signed(value) => write!(f, "{value}"),
            Self::Unsigned(value) => write!(f, "{value}"),
            Self::Float(value) => write!(f, "{value}"),
        }
    }
}

macro_rules! impl_from_signed {
    ($($ty:ty),*) => {
        $(impl From<$ty> for Value {
            fn from(value: $ty) -> Self {
                Self::Signed(i64::from(value))
            }
        })*
    };
}

macro_rules! impl_from_unsigned {
    ($($ty:ty),*) => {
        $(impl From<$ty> for Value {
            fn from(value: $ty) -> Self {
                Self::Unsigned(u64::from(value))
            }
        })*
    };
}

impl_from_signed!(i8, i16, i32, i64);
impl_from_unsigned!(u8, u16, u32, u64);

/// Integers that may not fit into 64 bits become numbers if they fit, or else strings.
macro_rules! impl_from_wide {
    ($($ty:ty => $variant:ident($target:ty)),*) => {
        $(impl From<$ty> for Value {
            fn from(value: $ty) -> Self {
                <$target>::try_from(value)
                    .map_or_else(|_| Self::String(value.to_string()), Self::$variant)
            }
        })*
    };
}

impl_from_wide!(
    isize => Signed(i64),
    i128 => Signed(i64),
    usize => Unsigned(u64),
    u128 => Unsigned(u64)
);

impl From<char> for Value {
    fn from(value: char) -> Self {
        Self::String(value.to_string())
    }
}

impl From<std::borrow::Cow<'_, str>> for Value {
    fn from(value: std::borrow::Cow<'_, str>) -> Self {
        Self::String(value.into_owned())
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&String> for Value {
    fn from(value: &String) -> Self {
        Self::String(value.clone())
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<f32> for Value {
    fn from(value: f32) -> Self {
        Self::Float(f64::from(value))
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<&Path> for Value {
    fn from(value: &Path) -> Self {
        Self::String(value.display().to_string())
    }
}

impl From<PathBuf> for Value {
    fn from(value: PathBuf) -> Self {
        Self::String(value.display().to_string())
    }
}

/// Structured field attached to a report.
///
/// Its [`Debug`] output redacts sensitive and secret values, like rendering does. Its
/// `Serialize` implementation, with the `serde` feature, does not; export reports with
/// [`Report::export_with`](crate::Report::export_with) to redact them.
#[derive(Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct Field {
    /// Field key.
    pub key: String,
    /// Field value.
    pub value: Value,
    /// Field visibility.
    pub visibility: Visibility,
}

impl std::fmt::Debug for Field {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut debug = f.debug_struct("Field");
        debug.field("key", &self.key);
        if self.visibility == Visibility::Public {
            debug.field("value", &self.value);
        } else {
            debug.field("value", &format_args!("<redacted:{}>", self.visibility));
        }
        debug.field("visibility", &self.visibility).finish()
    }
}

impl Field {
    /// Create a public field.
    #[must_use]
    pub fn public(key: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            visibility: Visibility::Public,
        }
    }

    /// Create a sensitive field.
    #[must_use]
    pub fn sensitive(key: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            visibility: Visibility::Sensitive,
        }
    }

    /// Create a secret field.
    #[must_use]
    pub fn secret(key: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            visibility: Visibility::Secret,
        }
    }
}

/// Serialization of floats that keeps non-finite values, which JSON has no numbers for.
#[cfg(feature = "serde")]
mod float_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    enum Repr<'a> {
        Number(f64),
        Text(std::borrow::Cow<'a, str>),
    }

    #[allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "required by `serde(with)`"
    )]
    pub(super) fn serialize<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
        match *value {
            value if value.is_finite() => Repr::Number(value),
            value if value.is_nan() => Repr::Text("NaN".into()),
            value if value > 0.0 => Repr::Text("inf".into()),
            _ => Repr::Text("-inf".into()),
        }
        .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
        match Repr::deserialize(deserializer)? {
            Repr::Number(value) => Ok(value),
            Repr::Text(text) => match &*text {
                "NaN" => Ok(f64::NAN),
                "inf" => Ok(f64::INFINITY),
                "-inf" => Ok(f64::NEG_INFINITY),
                other => Err(serde::de::Error::custom(format!("invalid float {other:?}"))),
            },
        }
    }
}
