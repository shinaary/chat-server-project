use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// اطلاعات ذخیره‌شده‌ی هر کاربر. رمز عبور هرگز به‌صورت متن ساده نگه‌داری
/// نمی‌شود؛ فقط هش آن (به همراه salt مخصوص خودش) ذخیره می‌شود.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRecord {
    pub username: String,
    pub password_hash: String,
    pub salt: String,
}

/// نوع فضای گفتگو. Group: همه‌ی اعضا اجازه‌ی ارسال دارند.
/// Channel: فقط مالک و کاربرانی که صراحتاً مجوز گرفته‌اند اجازه‌ی ارسال
/// دارند؛ بقیه‌ی اعضا فقط می‌خوانند.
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
    /// فقط برای Channel معنا دارد: زیرمجموعه‌ای از members که مجوز
    /// ارسال پیام دارند.
    pub posters: Vec<String>,
}

impl Room {
    /// قانون مجوز ارسال دقیقاً همین‌جا، کنار خودِ داده، تعریف شده است
    /// (الگوی Information Expert).
    pub fn can_post(&self, username: &str) -> bool {
        match self.kind {
            RoomKind::Group => self.members.iter().any(|m| m == username),
            RoomKind::Channel => {
                self.owner == username || self.posters.iter().any(|p| p == username)
            }
        }
    }
}

/// یک پیام ذخیره‌شده — چه در تاریخچه‌ی یک گروه/کانال، چه در صف پیام‌های
/// خصوصیِ در انتظار تحویل به یک کاربر آفلاین.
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

/// یک «عکس فوری» کامل از داده‌های سرور که روی دیسک ذخیره و از روی آن
/// بازیابی می‌شود. برخلاف پروژه‌های قبلی که Storage<T> روی یک لیست از
/// رکوردها کار می‌کرد، اینجا کل وضعیت سرور یک‌جا (اتمیک) ذخیره می‌شود؛
/// چون بخش‌های مختلف state (کاربران، اتاق‌ها، پیام‌ها) به هم وابسته‌اند
/// و باید همیشه با هم سازگار بمانند.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub users: HashMap<String, UserRecord>,
    pub rooms: HashMap<u32, Room>,
    pub next_room_id: u32,
    pub room_messages: HashMap<u32, Vec<StoredMessage>>,
    pub pending_dm: HashMap<String, Vec<StoredMessage>>,
}
