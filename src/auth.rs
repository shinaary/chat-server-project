use rand::Rng;
use sha2::{Digest, Sha256};

/// رمز عبور را همراه با یک salt تصادفی هش می‌کند. استفاده از salt باعث
/// می‌شود دو کاربر با رمز عبور یکسان، هش یکسانی نداشته باشند — این جلوی
/// حمله‌ی rainbow-table را می‌گیرد.
pub fn hash_password(password: &str, salt: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(password.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// یک رشته‌ی تصادفی ۱۶ کاراکتری (هگزادسیمال) برای استفاده به‌عنوان salt.
pub fn generate_salt() -> String {
    let mut rng = rand::thread_rng();
    (0..16).map(|_| format!("{:x}", rng.gen_range(0u8..16))).collect()
}
