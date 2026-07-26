use crate::protocol::FileTarget;

pub struct PendingUpload {
    pub transfer_id: u32,
    pub filename: String,
    pub target: FileTarget,
    pub buffer: Vec<u8>,
    pub total_size: u64,
}
