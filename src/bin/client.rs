use std::collections::HashMap;
use std::path::Path;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::OwnedWriteHalf;
use tokio::net::TcpStream;

use food_chat::protocol::{FileTarget, Request, Response, FILE_CHUNK_SIZE, MAX_FILE_SIZE_BYTES};

const SERVER_ADDR: &str = "127.0.0.1:7878";
const DOWNLOADS_DIR: &str = "downloads";
const MAX_VOICE_SECONDS: u32 = 30;

struct IncomingFile {
    filename: String,
    buffer: Vec<u8>,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let stream = TcpStream::connect(SERVER_ADDR).await?;
    println!("✅ Connected to server {}.", SERVER_ADDR);
    print_help();

    let (read_half, mut write_half) = stream.into_split();
    let mut server_reader = BufReader::new(read_half);
    let mut stdin = BufReader::new(tokio::io::stdin());

    let mut user_input = String::new();
    let mut server_line = String::new();
    let mut incoming: HashMap<u32, IncomingFile> = HashMap::new();

    loop {
        user_input.clear();
        print!("> ");
        use std::io::Write;
        std::io::stdout().flush()?;

        tokio::select! {
            result = stdin.read_line(&mut user_input) => {
                let bytes_read = result?;
                if bytes_read == 0 { break; }
                let trimmed = user_input.trim();
                if trimmed.is_empty() { continue; }
                if trimmed == "/quit" { break; }
                if trimmed == "/help" { print_help(); continue; }

                if let Some(rest) = trimmed.strip_prefix("/roomfile ") {
                    handle_send_file_command(&mut write_half, rest, true).await?;
                    continue;
                }
                if let Some(rest) = trimmed.strip_prefix("/dmfile ") {
                    handle_send_file_command(&mut write_half, rest, false).await?;
                    continue;
                }
                if let Some(rest) = trimmed.strip_prefix("/voiceroom ") {
                    handle_voice_command(&mut write_half, rest, true).await?;
                    continue;
                }
                if let Some(rest) = trimmed.strip_prefix("/voicedm ") {
                    handle_voice_command(&mut write_half, rest, false).await?;
                    continue;
                }
                if let Some(path) = trimmed.strip_prefix("/play ") {
                    handle_play_command(path.trim()).await;
                    continue;
                }

                match parse_command(trimmed) {
                    Some(req) => {
                        let json = serde_json::to_string(&req).unwrap_or_default();
                        write_half.write_all(json.as_bytes()).await?;
                        write_half.write_all(b"\n").await?;
                    }
                    None => println!("❓ Unknown or incomplete command. Type /help."),
                }
            }

            result = server_reader.read_line(&mut server_line) => {
                let bytes_read = result?;
                if bytes_read == 0 {
                    println!("Server closed the connection.");
                    break;
                }
                match serde_json::from_str::<Response>(server_line.trim()) {
                    Ok(resp) => handle_response(resp, &mut incoming),
                    Err(_) => println!("⚠️  Invalid response received from server."),
                }
                server_line.clear();
            }
        }
    }

    Ok(())
}

async fn handle_send_file_command(
    write_half: &mut OwnedWriteHalf,
    rest: &str,
    is_room: bool,
) -> std::io::Result<()> {
    let mut parts = rest.splitn(2, ' ');
    let (Some(target_str), Some(path)) = (parts.next(), parts.next()) else {
        if is_room {
            println!("❓ Usage: /roomfile <room_id> <path>");
        } else {
            println!("❓ Usage: /dmfile <username> <path>");
        }
        return Ok(());
    };

    let target = match resolve_target(target_str, is_room) {
        Some(t) => t,
        None => return Ok(()),
    };

    send_file(write_half, target, path).await
}

/// ضبط صدا برای N ثانیه و ارسال خودکار آن به‌عنوان فایل صوتی. ضبط روی
/// یک ترد جدا (spawn_blocking) انجام می‌شود تا runtime کلاینت را در آن
/// چند ثانیه بلاک نکند.
async fn handle_voice_command(write_half: &mut OwnedWriteHalf, rest: &str, is_room: bool) -> std::io::Result<()> {
    let mut parts = rest.splitn(2, ' ');
    let (Some(target_str), Some(secs_str)) = (parts.next(), parts.next()) else {
        if is_room {
            println!("❓ Usage: /voiceroom <room_id> <seconds>");
        } else {
            println!("❓ Usage: /voicedm <username> <seconds>");
        }
        return Ok(());
    };

    let Ok(seconds) = secs_str.trim().parse::<u32>() else {
        println!("❓ Invalid duration.");
        return Ok(());
    };
    if seconds == 0 || seconds > MAX_VOICE_SECONDS {
        println!("❓ Duration must be between 1 and {} seconds.", MAX_VOICE_SECONDS);
        return Ok(());
    }

    let target = match resolve_target(target_str, is_room) {
        Some(t) => t,
        None => return Ok(()),
    };

    let temp_path = std::env::temp_dir().join(format!("voice_{}.wav", rand::random::<u32>()));
    println!("🎙️  Recording for {} second(s)... speak now.", seconds);

    let record_path = temp_path.clone();
    let record_result =
        tokio::task::spawn_blocking(move || food_chat::audio::record_to_wav(&record_path, seconds)).await;

    match record_result {
        Ok(Ok(())) => {
            println!("🎙️  Recording finished. Sending...");
            send_file(write_half, target, &temp_path.to_string_lossy()).await?;
            let _ = std::fs::remove_file(&temp_path);
        }
        Ok(Err(e)) => println!("⚠️  Recording failed: {}", e),
        Err(e) => println!("⚠️  Recording task panicked: {}", e),
    }

    Ok(())
}

async fn handle_play_command(path: &str) {
    if path.is_empty() {
        println!("❓ Usage: /play <path>");
        return;
    }
    println!("🔊 Playing {}...", path);
    let path_owned = path.to_string();
    let result = tokio::task::spawn_blocking(move || food_chat::audio::play_wav(Path::new(&path_owned))).await;
    match result {
        Ok(Ok(())) => println!("✅ Playback finished."),
        Ok(Err(e)) => println!("⚠️  Playback failed: {}", e),
        Err(e) => println!("⚠️  Playback task panicked: {}", e),
    }
}

fn resolve_target(target_str: &str, is_room: bool) -> Option<FileTarget> {
    if is_room {
        match target_str.parse::<u32>() {
            Ok(id) => Some(FileTarget::Room(id)),
            Err(_) => {
                println!("❓ Invalid room id.");
                None
            }
        }
    } else {
        Some(FileTarget::User(target_str.to_string()))
    }
}

async fn send_file(write_half: &mut OwnedWriteHalf, target: FileTarget, path: &str) -> std::io::Result<()> {
    let file_path = Path::new(path);
    let data = match std::fs::read(file_path) {
        Ok(d) => d,
        Err(e) => {
            println!("⚠️  Could not read file \"{}\": {}", path, e);
            return Ok(());
        }
    };

    if data.len() as u64 > MAX_FILE_SIZE_BYTES {
        println!("❌ File too large: max allowed size is {} MB", MAX_FILE_SIZE_BYTES / (1024 * 1024));
        return Ok(());
    }

    let filename = file_path
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let transfer_id: u32 = rand::random();

    write_request(
        write_half,
        &Request::FileStart { transfer_id, target, filename: filename.clone(), total_size: data.len() as u64 },
    )
    .await?;

    for chunk in data.chunks(FILE_CHUNK_SIZE) {
        write_request(write_half, &Request::FileChunk { transfer_id, data_base64: STANDARD.encode(chunk) }).await?;
    }

    write_request(write_half, &Request::FileEnd { transfer_id }).await?;

    println!("📤 Sending \"{}\" ({} bytes)...", filename, data.len());
    Ok(())
}

async fn write_request(write_half: &mut OwnedWriteHalf, req: &Request) -> std::io::Result<()> {
    let json = serde_json::to_string(req).unwrap_or_default();
    write_half.write_all(json.as_bytes()).await?;
    write_half.write_all(b"\n").await?;
    Ok(())
}

fn print_help() {
    println!(
        "\nCommands:\n\
         \x20 /register <user> <pass>        Register a new account\n\
         \x20 /login <user> <pass>           Log in\n\
         \x20 /creategroup <name>            Create a group (all members can post)\n\
         \x20 /createchannel <name>          Create a channel (only owner/granted users can post)\n\
         \x20 /join <room_id>                Join a group or follow a channel\n\
         \x20 /rooms                         List groups and channels\n\
         \x20 /msg <room_id> <text>          Send a message to a group or channel\n\
         \x20 /history <room_id>             Show the last messages of a room\n\
         \x20 /grant <room_id> <user>        (channel owner only) grant posting permission\n\
         \x20 /dm <user> <text>              Send a direct message (queued if user is offline)\n\
         \x20 /roomfile <room_id> <path>     Send a local file to a group or channel\n\
         \x20 /dmfile <user> <path>          Send a local file directly to a user\n\
         \x20 /voiceroom <room_id> <secs>    Record a voice message and send it to a room\n\
         \x20 /voicedm <user> <secs>         Record a voice message and send it to a user\n\
         \x20 /play <path>                   Play a local WAV file (e.g. a received voice message)\n\
         \x20 /help                          Show this help\n\
         \x20 /quit                          Quit\n\
         \x20 Received files are saved under ./{}/\n",
        DOWNLOADS_DIR
    );
}

fn parse_command(line: &str) -> Option<Request> {
    let mut parts = line.splitn(2, ' ');
    let cmd = parts.next()?;
    let rest = parts.next().unwrap_or("").trim();

    match cmd {
        "/register" => {
            let mut p = rest.splitn(2, ' ');
            let user = p.next()?.to_string();
            let pass = p.next()?.to_string();
            Some(Request::Register { username: user, password: pass })
        }
        "/login" => {
            let mut p = rest.splitn(2, ' ');
            let user = p.next()?.to_string();
            let pass = p.next()?.to_string();
            Some(Request::Login { username: user, password: pass })
        }
        "/creategroup" => {
            if rest.is_empty() { return None; }
            Some(Request::CreateGroup { name: rest.to_string() })
        }
        "/createchannel" => {
            if rest.is_empty() { return None; }
            Some(Request::CreateChannel { name: rest.to_string() })
        }
        "/join" => {
            let room_id: u32 = rest.parse().ok()?;
            Some(Request::JoinRoom { room_id })
        }
        "/rooms" => Some(Request::ListRooms),
        "/msg" => {
            let mut p = rest.splitn(2, ' ');
            let room_id: u32 = p.next()?.parse().ok()?;
            let content = p.next().unwrap_or("").to_string();
            if content.is_empty() { return None; }
            Some(Request::SendRoom { room_id, content })
        }
        "/history" => {
            let room_id: u32 = rest.parse().ok()?;
            Some(Request::RoomHistory { room_id })
        }
        "/grant" => {
            let mut p = rest.splitn(2, ' ');
            let room_id: u32 = p.next()?.parse().ok()?;
            let username = p.next()?.to_string();
            if username.is_empty() { return None; }
            Some(Request::GrantPost { room_id, username })
        }
        "/dm" => {
            let mut p = rest.splitn(2, ' ');
            let to = p.next()?.to_string();
            let content = p.next().unwrap_or("").to_string();
            if content.is_empty() { return None; }
            Some(Request::SendDirect { to, content })
        }
        _ => None,
    }
}

fn handle_response(resp: Response, incoming: &mut HashMap<u32, IncomingFile>) {
    match resp {
        Response::Ok { message } => println!("✅ {}", message),
        Response::Error { message } => println!("❌ {}", message),
        Response::RoomCreated { room_id, name, kind } => {
            println!("🏠 {} \"{}\" created (id: {})", kind, name, room_id)
        }
        Response::Rooms { rooms } => {
            if rooms.is_empty() {
                println!("📭 No groups or channels yet.");
            } else {
                println!("📋 Groups and channels:");
                for r in rooms {
                    println!(
                        "   #{} [{}] {} — owner: {} ({} member(s))",
                        r.id, r.kind, r.name, r.owner, r.member_count
                    );
                }
            }
        }
        Response::Chat { from, room_id, content } => match room_id {
            Some(id) => println!("💬 [#{}] {}: {}", id, from, content),
            None => println!("✉️  (direct) {}: {}", from, content),
        },
        Response::History { room_id, messages } => {
            if messages.is_empty() {
                println!("📭 No message history for room #{}.", room_id);
            } else {
                println!("🕘 Last messages in room #{}:", room_id);
                for m in messages {
                    println!("   [{}] {}: {}", m.timestamp, m.from, m.content);
                }
            }
        }

        Response::FileIncomingStart { transfer_id, from, filename, total_size, room_id } => {
            let where_str = match room_id {
                Some(id) => format!(" in room #{}", id),
                None => " (direct)".to_string(),
            };
            println!("📥 Incoming file \"{}\" from {}{} ({} bytes)...", filename, from, where_str, total_size);
            incoming.insert(transfer_id, IncomingFile { filename, buffer: Vec::with_capacity(total_size as usize) });
        }
        Response::FileChunk { transfer_id, data_base64 } => {
            if let Some(file) = incoming.get_mut(&transfer_id) {
                if let Ok(bytes) = STANDARD.decode(data_base64.as_bytes()) {
                    file.buffer.extend_from_slice(&bytes);
                }
            }
        }
        Response::FileIncomingEnd { transfer_id } => {
            if let Some(file) = incoming.remove(&transfer_id) {
                if let Err(e) = std::fs::create_dir_all(DOWNLOADS_DIR) {
                    println!("⚠️  Could not create downloads folder: {}", e);
                    return;
                }
                let path = Path::new(DOWNLOADS_DIR).join(&file.filename);
                match std::fs::write(&path, &file.buffer) {
                    Ok(_) => {
                        println!("✅ File saved to {}", path.display());
                        if file.filename.to_lowercase().ends_with(".wav") {
                            println!("🔊 This looks like a voice message — play it with: /play {}", path.display());
                        }
                    }
                    Err(e) => println!("⚠️  Failed to save file: {}", e),
                }
            }
        }
    }
}
