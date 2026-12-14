//! Game session and world reference types.

use serde::{Deserialize, Serialize};

/// A reference to a world known to the world manager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct WorldRef {
    pub id: String,
    pub name: String,
}

/// How a session is played. Defaults to Singleplayer (wire payloads may
/// omit the field entirely).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionMode {
    #[default]
    Singleplayer,
    Multiplayer { server: String },
}

/// A play session request. The JSON form is the `session_json` payload of
/// `aether_session_start`: `{"world_id":"my-world","render_distance":8}` —
/// unknown fields are ignored, `mode` defaults to Singleplayer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GameSession {
    pub world_id: String,
    pub world_name: String,
    #[serde(default)]
    pub mode: SessionMode,
    pub render_distance: u8,
    /// Account display name when signed in; `None` for offline play where
    /// permitted. Authentication itself is an application service
    /// (`aether-auth`, MTS-001 section 10) and never bypassed here.
    #[serde(default)]
    pub account: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_parses_the_wire_contract_tolerantly() {
        let json = r#"{"world_id":"w1","world_name":"W","render_distance":8}"#;
        let s: GameSession = serde_json::from_str(json).unwrap();
        assert_eq!(s.mode, SessionMode::Singleplayer);
        assert!(s.account.is_none());
        assert_eq!(s.render_distance, 8);
    }
}
