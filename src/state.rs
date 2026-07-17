use std::collections::HashMap;
use std::sync::RwLock;
use tokio::sync::mpsc;

use crate::models::{Room, UserRecord};

/// وضعیت مشترک سرور که بین همه‌ی اتصالات هم‌زمان به اشتراک گذاشته
/// می‌شود. از std::sync::RwLock استفاده شده (نه tokio::sync::RwLock)
/// چون هر بار فقط برای یک عملیات سریع و سنکرون قفل می‌شود و هرگز حین
/// نگه‌داشتن لاک از await استفاده نمی‌کنیم؛ در این حالت RwLock استاندارد
/// سربار کمتری نسبت به نسخه‌ی async دارد.
pub struct AppState {
    pub users: RwLock<HashMap<String, UserRecord>>,
    pub rooms: RwLock<HashMap<u32, Room>>,
    /// کاربرانی که هم‌اکنون وارد شده‌اند: نام‌کاربری -> کانال ارسال پیام
    /// به همان اتصال (برای پخش پیام‌های دیگران به این کاربر).
    pub online: RwLock<HashMap<String, mpsc::Sender<String>>>,
    pub next_room_id: RwLock<u32>,
}

impl AppState {
    pub fn new() -> Self {
        AppState {
            users: RwLock::new(HashMap::new()),
            rooms: RwLock::new(HashMap::new()),
            online: RwLock::new(HashMap::new()),
            next_room_id: RwLock::new(1),
        }
    }
}
