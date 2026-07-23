use serde::{Deserialize, Serialize};

use crate::models::{RoomKind, StoredMessage};

/// هر پیامی که کلاینت به سرور می‌فرستد یکی از این نوع‌هاست.
/// فیلد "type" در JSON مشخص می‌کند کدام واریانت است (internally tagged).
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Request {
    Register { username: String, password: String },
    Login { username: String, password: String },
    CreateGroup { name: String },
    CreateChannel { name: String },
    JoinRoom { room_id: u32 },
    ListRooms,
    SendRoom { room_id: u32, content: String },
    SendDirect { to: String, content: String },
    GrantPost { room_id: u32, username: String },
    /// دریافت چند پیام آخر یک گروه یا کانال (برای همین، این ویژگی
    /// دقیقاً در فاز ۴ اضافه شد: بدون ذخیره‌سازی پایدار، تاریخچه‌ای
    /// برای برگرداندن وجود نداشت).
    RoomHistory { room_id: u32 },
}

/// هر پیامی که سرور برمی‌گرداند یکی از این نوع‌هاست. Chat هم برای پاسخ
/// مستقیم و هم برای پیام‌هایی که از طرف کاربران دیگر push می‌شوند
/// استفاده می‌شود.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Response {
    Ok { message: String },
    Error { message: String },
    RoomCreated { room_id: u32, name: String, kind: RoomKind },
    Rooms { rooms: Vec<RoomInfo> },
    Chat { from: String, room_id: Option<u32>, content: String },
    History { room_id: u32, messages: Vec<StoredMessage> },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RoomInfo {
    pub id: u32,
    pub name: String,
    pub kind: RoomKind,
    pub owner: String,
    pub member_count: usize,
}
