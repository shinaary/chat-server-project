use serde::{Deserialize, Serialize};

use crate::models::RoomKind;

/// هر پیامی که کلاینت به سرور می‌فرستد یکی از این نوع‌هاست.
/// فیلد "type" در JSON مشخص می‌کند کدام واریانت است (internally tagged).
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Request {
    Register { username: String, password: String },
    Login { username: String, password: String },
    CreateGroup { name: String },
    CreateChannel { name: String },
    /// عضویت در یک گروه یا دنبال کردن یک کانال (هر دو با یک دستور)
    JoinRoom { room_id: u32 },
    ListRooms,
    /// ارسال پیام به یک گروه یا کانال. سرور بر اساس نوع فضا و نقش
    /// کاربر تصمیم می‌گیرد که آیا اجازه دارد یا نه.
    SendRoom { room_id: u32, content: String },
    SendDirect { to: String, content: String },
    /// فقط مالک کانال می‌تواند این را بفرستد: به یک عضو مجوز ارسال بدهد.
    GrantPost { room_id: u32, username: String },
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
    RoomCreated { room_id: u32, name: String, kind: RoomKind },
    Rooms { rooms: Vec<RoomInfo> },
    Chat { from: String, room_id: Option<u32>, content: String },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RoomInfo {
    pub id: u32,
    pub name: String,
    pub kind: RoomKind,
    pub owner: String,
    pub member_count: usize,
}
