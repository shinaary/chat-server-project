use std::collections::HashMap;
use std::sync::RwLock;
use tokio::sync::mpsc;

use crate::models::{Room, Snapshot, StoredMessage, UserRecord};

/// وضعیت مشترک سرور که بین همه‌ی اتصالات هم‌زمان به اشتراک گذاشته
/// می‌شود. از std::sync::RwLock استفاده شده (نه tokio::sync::RwLock)
/// چون هر بار فقط برای یک عملیات سریع و سنکرون قفل می‌شود و هرگز حین
/// نگه‌داشتن لاک از await استفاده نمی‌کنیم.
pub struct AppState {
    pub users: RwLock<HashMap<String, UserRecord>>,
    pub rooms: RwLock<HashMap<u32, Room>>,
    /// کاربرانی که هم‌اکنون وارد شده‌اند. این فیلد عمداً در Snapshot
    /// ذخیره نمی‌شود؛ وضعیت آنلاین‌بودن معنایی برای «بعد از ری‌استارت
    /// سرور» ندارد.
    pub online: RwLock<HashMap<String, mpsc::Sender<String>>>,
    pub next_room_id: RwLock<u32>,
    pub room_messages: RwLock<HashMap<u32, Vec<StoredMessage>>>,
    pub pending_dm: RwLock<HashMap<String, Vec<StoredMessage>>>,
}

impl AppState {
    /// سرور را از یک Snapshot بازیابی‌شده از دیسک می‌سازد (یا از یک
    /// Snapshot پیش‌فرض و خالی، اگر این اولین اجرای سرور باشد).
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

    /// یک عکس فوری سازگار از وضعیت فعلی سرور می‌سازد (برای ذخیره‌سازی
    /// دوره‌ای توسط ترد پس‌زمینه). هر فیلد جداگانه و به‌سرعت قفل و کپی
    /// می‌شود؛ کل عملیات هرگز طولانی یا async نیست.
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
