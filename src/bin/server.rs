use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use food_chat::commands::handle_request;
use food_chat::protocol::{Request, Response};
use food_chat::state::AppState;

const ADDR: &str = "127.0.0.1:7878";

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind(ADDR).await?;
    println!("🚀 Server listening on {}...", ADDR);

    let state = Arc::new(AppState::new());

    loop {
        let (socket, addr) = listener.accept().await?;
        let state = state.clone();
        println!("🔌 New connection: {}", addr);

        tokio::spawn(async move {
            if let Err(e) = handle_connection(socket, state).await {
                eprintln!("⚠️  Error communicating with {}: {}", addr, e);
            }
            println!("❌ Connection {} closed", addr);
        });
    }
}

async fn handle_connection(socket: TcpStream, state: Arc<AppState>) -> std::io::Result<()> {
    let (read_half, mut write_half) = socket.into_split();
    let mut reader = BufReader::new(read_half);

    let (tx, mut rx) = mpsc::channel::<String>(100);

    // تسک نویسنده: تنها جایی که واقعاً روی این سوکت می‌نویسد. هم پاسخ
    // درخواست‌های خودِ این کلاینت، و هم پیام‌هایی که کاربران دیگر برایش
    // می‌فرستند (broadcast)، همگی از همین یک صف عبور می‌کنند تا دو تسک
    // مختلف هم‌زمان روی یک استریم ننویسند.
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
    let mut line = String::new();

    loop {
        line.clear();
        let bytes_read = reader.read_line(&mut line).await?;
        if bytes_read == 0 {
            break; // کلاینت اتصال را بست
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<Request>(trimmed) {
            Ok(req) => handle_request(req, &state, &mut current_user, &tx).await,
            Err(_) => Response::Error { message: "Invalid command".into() },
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
