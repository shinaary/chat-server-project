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
    /// کسانی که عضو این فضا هستند (برای Group یعنی می‌توانند بخوانند و
    /// بنویسند؛ برای Channel یعنی فقط می‌توانند بخوانند، مگر در posters هم باشند).
    pub members: Vec<String>,
    /// فقط برای Channel معنا دارد: زیرمجموعه‌ای از members که مجوز
    /// ارسال پیام دارند. برای Group نادیده گرفته می‌شود چون همه‌ی
    /// اعضای گروه به‌طور پیش‌فرض اجازه‌ی ارسال دارند.
    pub posters: Vec<String>,
}

impl Room {
    /// قانون مجوز ارسال دقیقاً همین‌جا، کنار خودِ داده، تعریف شده است
    /// (الگوی Information Expert) — نه در لایه‌ی commands، چون این
    /// یک قاعده‌ی ذاتیِ خودِ «فضای گفتگو» است، نه منطق پردازش درخواست.
    pub fn can_post(&self, username: &str) -> bool {
        match self.kind {
            RoomKind::Group => self.members.iter().any(|m| m == username),
            RoomKind::Channel => {
                self.owner == username || self.posters.iter().any(|p| p == username)
            }
        }
    }
}
