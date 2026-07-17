use serde::{Deserialize, Serialize};

/// هر پیامی که کلاینت به سرور می‌فرستد یکی از این نوع‌هاست.
/// فیلد "type" در JSON مشخص می‌کند کدام واریانت است (internally tagged).
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Request {
    Register { username: String, password: String },
    Login { username: String, password: String },
    CreateGroup { name: String },
    JoinGroup { room_id: u32 },
    ListRooms,
    SendGroup { room_id: u32, content: String },
    SendDirect { to: String, content: String },
}

/// هر پیامی که سرور برمی‌گرداند یکی از این نوع‌هاست. Chat هم برای پاسخ
/// مستقیم و هم برای پیام‌هایی که از طرف کاربران دیگر push می‌شوند
/// استفاده می‌شود — کلاینت فرقی بین این دو حالت قائل نیست، فقط هر پیامی
/// که از سرور می‌رسد را نمایش می‌دهد.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Response {
    Ok { message: String },
    Error { message: String },
    RoomCreated { room_id: u32, name: String },
    Rooms { rooms: Vec<RoomInfo> },
    Chat { from: String, room_id: Option<u32>, content: String },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RoomInfo {
    pub id: u32,
    pub name: String,
    pub member_count: usize,
}
