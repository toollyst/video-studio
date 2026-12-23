use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const KIND: &str = "project";
const VERSION: u32 = 1;

/// The project file: `project.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    format: String,
    /// The name people see.
    pub name: String,
    /// What a newer version wrote and this one does not know. Kept and written back.
    #[serde(flatten)]
    unknown: Map<String, Value>,
}

impl Project {
    /// An empty project.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            format: format!("{KIND}/{VERSION}"),
            name: name.into(),
            unknown: Map::new(),
        }
    }

    /// Reads the text of a project file.
    ///
    /// # Errors
    /// When the text is not a project, or a newer version of the format wrote it.
    pub fn open(text: &str) -> Result<Self, OpenError> {
        let value: Value =
            serde_json::from_str(text).map_err(|e| OpenError::NotReadable(e.to_string()))?;
        let format = value.get("format").and_then(Value::as_str);
        let version = format
            .and_then(|f| f.strip_prefix(KIND)?.strip_prefix('/'))
            .and_then(|v| v.parse::<u32>().ok())
            .ok_or(OpenError::NotAProject)?;
        if version > VERSION {
            return Err(OpenError::TooNew { version });
        }
        serde_json::from_value(value).map_err(|e| OpenError::NotReadable(e.to_string()))
    }

    /// The text to write to the file. The same project always gives the same text.
    #[must_use]
    pub fn to_text(&self) -> String {
        // A project holds only strings and JSON values, and those can always be written.
        let mut text = serde_json::to_string_pretty(self).unwrap_or_default();
        text.push('\n');
        text
    }
}

/// Why a project file could not be opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// The file is damaged. Holds where.
    NotReadable(String),
    /// The file is something else.
    NotAProject,
    /// A newer version of the format wrote it.
    TooNew {
        /// The version in the file.
        version: u32,
    },
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotReadable(why) => write!(f, "the project file is damaged: {why}"),
            Self::NotAProject => write!(f, "this file is not a project"),
            Self::TooNew { version } => write!(
                f,
                "a newer version made this project (format {version}, this one reads up to {VERSION})"
            ),
        }
    }
}

impl std::error::Error for OpenError {}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn what_a_newer_version_added_is_kept() {
        let text = "{\n  \"format\": \"project/1\",\n  \"name\": \"n\",\n  \"mood\": {\n    \"a\": 1\n  }\n}\n";
        assert_eq!(Project::open(text).unwrap().to_text(), text);
    }

    #[test]
    fn other_files_are_refused_with_a_reason() {
        assert!(matches!(Project::open("{"), Err(OpenError::NotReadable(_))));
        assert_eq!(Project::open("{}"), Err(OpenError::NotAProject));
        assert_eq!(Project::open("[]"), Err(OpenError::NotAProject));
        assert_eq!(
            Project::open(r#"{"format":"motion/1","name":"n"}"#),
            Err(OpenError::NotAProject)
        );
        assert_eq!(
            Project::open(r#"{"format":"project/2","name":"n"}"#),
            Err(OpenError::TooNew { version: 2 })
        );
        assert!(matches!(
            Project::open(r#"{"format":"project/1"}"#),
            Err(OpenError::NotReadable(_))
        ));
    }

    proptest! {
        #[test]
        fn saving_and_opening_changes_nothing(name in any::<String>()) {
            let project = Project::new(name);
            let text = project.to_text();
            let again = Project::open(&text).unwrap();
            prop_assert_eq!(&again, &project);
            prop_assert_eq!(again.to_text(), text);
        }

        #[test]
        fn no_text_makes_it_crash(text in any::<String>()) {
            let _ = Project::open(&text);
        }
    }
}
