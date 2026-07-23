use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::models::Snapshot;
use crate::state::AppState;
use crate::storage::{JsonStorage, Storage};

/// یک ترد پس‌زمینه‌ی واقعی (std::thread، نه async) که هر چند ثانیه یک‌بار
/// از وضعیت فعلی سرور یک عکس فوری می‌گیرد و آن را روی دیسک می‌نویسد.
///
/// چرا thread و نه tokio::spawn؟ چون این کار مستقل از هر اتصال شبکه‌ای
/// است و صرفاً به یک تایمر ساده نیاز دارد؛ اجرای آن روی یک ترد واقعی
/// جدا، runtime سرور را برای پردازش اتصالات کاملاً آزاد نگه می‌دارد. این
/// دقیقاً مشابه الگویی است که در پروژه‌های قبلی برای AuditLogger استفاده
/// شد: یک مسئولیتِ جانبی و مستقل، روی یک ترد جدا.
pub fn start_autosave(state: Arc<AppState>, storage: Arc<JsonStorage<Snapshot>>, interval_secs: u64) {
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(interval_secs));
        let snapshot = state.to_snapshot();
        match storage.save(&snapshot) {
            Ok(_) => println!("💾 Data autosaved."),
            Err(e) => eprintln!("⚠️  Failed to autosave data: {}", e),
        }
    });
}
