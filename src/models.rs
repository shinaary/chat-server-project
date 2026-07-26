use std::collections::HashMap;

use serde::{Deserialize, Serialize};


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRecord {
    pub username: String,
    pub password_hash: String,
    pub salt: String,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomKind {
    Group,
    Channel,
}

impl std::fmt::Display for RoomKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            RoomKind::Group => "Group",
            RoomKind::Channel => "Channel",
        };
        write!(f, "{}", s)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Room {
    pub id: u32,
    pub name: String,
    pub kind: RoomKind,
    pub owner: String,
    pub members: Vec<String>,
    pub posters: Vec<String>,
}

impl Room {
    pub fn can_post(&self, username: &str) -> bool {
        match self.kind {
            RoomKind::Group => self.members.iter().any(|m| m == username),
            RoomKind::Channel => {
                self.owner == username || self.posters.iter().any(|p| p == username)
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredMessage {
    pub from: String,
    pub content: String,
    pub timestamp: String,
}

impl StoredMessage {
    pub fn now(from: String, content: String) -> Self {
        StoredMessage {
            from,
            content,
            timestamp: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub users: HashMap<String, UserRecord>,
    pub rooms: HashMap<u32, Room>,
    pub next_room_id: u32,
    pub room_messages: HashMap<u32, Vec<StoredMessage>>,
    pub pending_dm: HashMap<String, Vec<StoredMessage>>,
}
