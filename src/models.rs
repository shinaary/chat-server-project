use serde::{Deserialize, Serialize};

/// اطلاعات ذخیره‌شده‌ی هر کاربر. رمز عبور هرگز به‌صورت متن ساده نگه‌داری
/// نمی‌شود؛ فقط هش آن (به همراه salt مخصوص خودش) ذخیره می‌شود.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRecord {
    pub username: String,
    pub password_hash: String,
    pub salt: String,
}

/// یک گروه گفتگو. در فاز ۳، نوع «کانال» و مفهوم مجوز ارسال به همین ساختار
/// اضافه خواهد شد.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Room {
    pub id: u32,
    pub name: String,
    pub members: Vec<String>,
}
