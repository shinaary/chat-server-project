use serde::{Deserialize, Serialize};

use crate::models::{RoomKind, StoredMessage};

/// حداکثر حجم مجاز فایل: ۱۰ مگابایت.
pub const MAX_FILE_SIZE_BYTES: u64 = 10 * 1024 * 1024;
/// اندازه‌ی هر تکه (chunk) هنگام انتقال فایل، بر حسب بایت.
pub const FILE_CHUNK_SIZE: usize = 4096;

/// مقصد یک فایل ارسالی: یک گروه/کانال یا یک کاربر مشخص (DM).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FileTarget {
    Room(u32),
    User(String),
}

/// هر پیامی که کلاینت به سرور می‌فرستد یکی از این نوع‌هاست.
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
    RoomHistory { room_id: u32 },

    /// شروع یک انتقال فایل جدید. transfer_id توسط خودِ کلاینت تولید
    /// می‌شود (نه سرور) تا نیازی به رفت‌وبرگشت شبکه قبل از فرستادن
    /// تکه‌ها نباشد.
    FileStart { transfer_id: u32, target: FileTarget, filename: String, total_size: u64 },
    /// یک تکه از فایل، به‌صورت base64.
    FileChunk { transfer_id: u32, data_base64: String },
    /// پایان انتقال؛ سرور از اینجا بررسی می‌کند که همه‌ی بایت‌ها رسیده‌اند.
    FileEnd { transfer_id: u32 },
}

/// هر پیامی که سرور برمی‌گرداند یکی از این نوع‌هاست.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Response {
    Ok { message: String },
    Error { message: String },
    RoomCreated { room_id: u32, name: String, kind: RoomKind },
    Rooms { rooms: Vec<RoomInfo> },
    Chat { from: String, room_id: Option<u32>, content: String },
    History { room_id: u32, messages: Vec<StoredMessage> },

    /// به گیرنده(های) آنلاین فرستاده می‌شود تا بدانند یک فایل جدید در
    /// راه است و باید شروع به جمع‌آوری تکه‌ها کنند.
    FileIncomingStart {
        transfer_id: u32,
        from: String,
        filename: String,
        total_size: u64,
        room_id: Option<u32>,
    },
    FileChunk { transfer_id: u32, data_base64: String },
    FileIncomingEnd { transfer_id: u32 },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RoomInfo {
    pub id: u32,
    pub name: String,
    pub kind: RoomKind,
    pub owner: String,
    pub member_count: usize,
}
