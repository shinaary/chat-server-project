use std::collections::HashMap;
use std::sync::RwLock;
use tokio::sync::mpsc;

use crate::models::{Room, Snapshot, StoredMessage, UserRecord};

pub struct AppState {
    pub users: RwLock<HashMap<String, UserRecord>>,
    pub rooms: RwLock<HashMap<u32, Room>>,
    pub online: RwLock<HashMap<String, mpsc::Sender<String>>>,
    pub next_room_id: RwLock<u32>,
    pub room_messages: RwLock<HashMap<u32, Vec<StoredMessage>>>,
    pub pending_dm: RwLock<HashMap<String, Vec<StoredMessage>>>,
}

impl AppState {
    pub fn from_snapshot(snapshot: Snapshot) -> Self {
        AppState {
            users: RwLock::new(snapshot.users),
            rooms: RwLock::new(snapshot.rooms),
            online: RwLock::new(HashMap::new()),
            next_room_id: RwLock::new(if snapshot.next_room_id == 0 { 1 } else { snapshot.next_room_id }),
            room_messages: RwLock::new(snapshot.room_messages),
            pending_dm: RwLock::new(snapshot.pending_dm),
        }
    }

    pub fn to_snapshot(&self) -> Snapshot {
        Snapshot {
            users: self.users.read().unwrap().clone(),
            rooms: self.rooms.read().unwrap().clone(),
            next_room_id: *self.next_room_id.read().unwrap(),
            room_messages: self.room_messages.read().unwrap().clone(),
            pending_dm: self.pending_dm.read().unwrap().clone(),
        }
    }
}
