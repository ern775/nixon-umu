use serde::de::{Deserialize, Deserializer};
use serde::ser::{SerializeMap, Serializer};
use serde_json::{Map, Value};

use crate::shortcut::Shortcut;

pub fn serialize<S: Serializer>(shortcuts: &[Shortcut], serializer: S) -> Result<S::Ok, S::Error> {
    let mut map = serializer.serialize_map(Some(shortcuts.len()))?;
    for shortcut in shortcuts {
        map.serialize_entry(&shortcut.name, shortcut)?;
    }
    map.end()
}

pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Shortcut>, D::Error> {
    Map::<String, Value>::deserialize(deserializer)?
        .into_iter()
        .map(|(name, value)| {
            let mut shortcut: Shortcut = serde_json::from_value(value)
                .map_err(|e| serde::de::Error::custom(format!("shortcut {name:?}: {e}")))?;
            shortcut.name = name;
            Ok(shortcut)
        })
        .collect()
}
