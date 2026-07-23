use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use food_chat::protocol::{Request, Response};

const SERVER_ADDR: &str = "127.0.0.1:7878";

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
                    Ok(resp) => print_response(resp),
                    Err(_) => println!("⚠️  Invalid response received from server."),
                }
                server_line.clear();
            }
        }
    }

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
         \x20 /help                          Show this help\n\
         \x20 /quit                          Quit\n"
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

fn print_response(resp: Response) {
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
    }
}
