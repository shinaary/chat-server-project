use crate::protocol::FileTarget;

/// وضعیت یک آپلود فایل که هنوز در حال دریافت است — فقط برای همین یک
/// اتصال TCP نگه‌داری می‌شود (نه در AppState مشترک)، چون یک انتقال فایل
/// معنایی جز در طول همان اتصال ندارد. هر اتصال در هر لحظه حداکثر یک
/// انتقال فعال دارد تا پروتکل و کد ساده بماند.
pub struct PendingUpload {
    pub transfer_id: u32,
    pub filename: String,
    pub target: FileTarget,
    pub buffer: Vec<u8>,
    pub total_size: u64,
}
