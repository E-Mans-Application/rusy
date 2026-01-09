use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize, Default)]
pub struct LineColLocation {
    pub line_start: usize,
    pub col_start: usize,
    pub line_end: usize,
    pub col_end: usize,
}

#[cfg(feature = "backend")]
impl From<pest::error::LineColLocation> for LineColLocation {
    fn from(value: pest::error::LineColLocation) -> Self {
        match value {
            pest::error::LineColLocation::Pos((line, col)) => Self {
                line_start: line,
                col_start: col,
                line_end: line,
                col_end: col,
            },
            pest::error::LineColLocation::Span((line_start, col_start), (line_end, col_end)) => {
                Self {
                    line_start,
                    col_start,
                    line_end,
                    col_end,
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Error {
    pub main: ErrorDescription,
    pub hints: Vec<ErrorDescription>,
}

#[cfg(feature = "backend")]
impl From<&rusy_lib::Error> for Error {
    fn from(value: &rusy_lib::Error) -> Self {
        let main = ErrorDescription::from(value);
        let hints = value.hints().iter().map(Into::into).collect();

        Self { main, hints }
    }
}

#[cfg(feature = "backend")]
impl From<rusy_lib::Error> for Error {
    fn from(value: rusy_lib::Error) -> Self {
        Self::from(&value)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorDescription {
    pub message: String,
    pub span: LineColLocation,
}

#[cfg(feature = "backend")]
impl From<&rusy_lib::Error> for ErrorDescription {
    fn from(value: &rusy_lib::Error) -> Self {
        Self {
            message: value.message(),
            span: value.location().map(Into::into).unwrap_or_default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warnings(pub Vec<Error>);

#[cfg(feature = "backend")]
impl From<rusy_lib::error::Warnings> for Warnings {
    fn from(value: rusy_lib::error::Warnings) -> Self {
        Self(
            value
                .into_iter()
                .map(|warning| Error::from(&warning))
                .collect(),
        )
    }
}
