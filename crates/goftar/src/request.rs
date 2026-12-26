//! What is asked, as all languages write it.

use goftar_core::speech::Wishes;
use serde::Deserialize;
use serde_json::{Map, Value};

/// What to say, by whom and how.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(try_from = "Map<String, Value>")]
pub struct Say {
    pub text: String,
    /// A voice that was added, or one of [`Goftar::voices`].
    pub voice: Option<String>,
    /// Whether takes are checked by the recogniser. Without it no rest and no tag of the text can be placed.
    pub check: bool,
    pub wishes: Wishes,
}
/// All fields stand side by side in the JSON. Serde's `flatten` would do that too, but it lets misspelt names pass.
impl TryFrom<Map<String, Value>> for Say {
    type Error = serde_json::Error;
    fn try_from(mut fields: Map<String, Value>) -> Result<Self, Self::Error> {
        let mut take = |name: &str| fields.remove(name).unwrap_or(Value::Null);
        let (text, voice, check) = (take("text"), take("voice"), take("check"));
        Ok(Self {
            text: serde_json::from_value(text)?,
            voice: serde_json::from_value(voice)?,
            check: serde_json::from_value::<Option<bool>>(check)?.unwrap_or(true),
            wishes: serde_json::from_value(Value::Object(fields))?,
        })
    }
}
