use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::models::Snapshot;
use crate::state::AppState;
use crate::storage::{JsonStorage, Storage};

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
