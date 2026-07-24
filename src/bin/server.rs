use std::path::PathBuf;
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use food_chat::commands::handle_request;
use food_chat::models::Snapshot;
use food_chat::persistence::start_autosave;
use food_chat::protocol::{Request, Response};
use food_chat::state::AppState;
use food_chat::storage::{JsonStorage, Storage};
use food_chat::transfer::PendingUpload;

const ADDR: &str = "127.0.0.1:7878";
const DATA_PATH: &str = "data/state.json";
const AUTOSAVE_INTERVAL_SECS: u64 = 5;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let storage = Arc::new(JsonStorage::<Snapshot>::new(PathBuf::from(DATA_PATH)));

    let snapshot = match storage.load() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("⚠️  Could not load saved data ({}); starting with an empty state.", e);
            Snapshot::default()
        }
    };
    println!(
        "📂 Loaded {} user(s) and {} room(s) from {}",
        snapshot.users.len(),
        snapshot.rooms.len(),
        DATA_PATH
    );

    let state = Arc::new(AppState::from_snapshot(snapshot));

    start_autosave(state.clone(), storage.clone(), AUTOSAVE_INTERVAL_SECS);

    let listener = TcpListener::bind(ADDR).await?;
    println!("🚀 Server listening on {}...", ADDR);

    loop {
        let (socket, addr) = listener.accept().await?;
        let state = state.clone();
        println!("🔌 New connection: {}", addr);

        tokio::spawn(async move {
            if let Err(e) = handle_connection(socket, state).await {
                eprintln!("⚠️  Error handling {}: {}", addr, e);
            }
            println!("❌ Connection closed: {}", addr);
        });
    }
}

async fn handle_connection(socket: TcpStream, state: Arc<AppState>) -> std::io::Result<()> {
    let (read_half, mut write_half) = socket.into_split();
    let mut reader = BufReader::new(read_half);

    let (tx, mut rx) = mpsc::channel::<String>(100);

    tokio::spawn(async move {
        while let Some(line) = rx.recv().await {
            if write_half.write_all(line.as_bytes()).await.is_err() {
                break;
            }
            if write_half.write_all(b"\n").await.is_err() {
                break;
            }
        }
    });

    let mut current_user: Option<String> = None;
    // هر اتصال حداکثر یک انتقال فایل فعال دارد؛ این متغیر محلی همان
    // وضعیت را بین درخواست‌های پیاپی FileStart/FileChunk/FileEnd همین
    // یک کلاینت نگه می‌دارد.
    let mut active_upload: Option<PendingUpload> = None;
    let mut line = String::new();

    loop {
        line.clear();
        let bytes_read = reader.read_line(&mut line).await?;
        if bytes_read == 0 {
            break;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<Request>(trimmed) {
            Ok(req) => handle_request(req, &state, &mut current_user, &tx, &mut active_upload).await,
            Err(_) => Response::Error { message: "Invalid request".into() },
        };

        let json = serde_json::to_string(&response).unwrap_or_default();
        if tx.send(json).await.is_err() {
            break;
        }
    }

    if let Some(username) = current_user.take() {
        state.online.write().unwrap().remove(&username);
    }

    Ok(())
}
