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
            // کاربر توی ترمینال یه چیزی تایپ کرد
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
                    None => println!("❓ Unknown command. Type /help."),
                }
            }

            // سرور یه پیام جدید فرستاد (چه پاسخ درخواست خودمون، چه پیام دیگران)
            result = server_reader.read_line(&mut server_line) => {
                let bytes_read = result?;
                if bytes_read == 0 {
                    println!("Server closed the connection.");
                    break;
                }
                match serde_json::from_str::<Response>(server_line.trim()) {
                    Ok(resp) => print_response(resp),
                    Err(_) => println!("⚠️  Received invalid response from server."),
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
         \x20 /register <user> <pass>   sign up\n\
         \x20 /login <user> <pass>      log in\n\
         \x20 /creategroup <name>       create a new group\n\
         \x20 /join <room_id>           join a group\n\
         \x20 /rooms                    list groups\n\
         \x20 /group <room_id> <text>   send a message to a group\n\
         \x20 /dm <user> <text>         private message\n\
         \x20 /help                     show this help\n\
         \x20 /quit                     quit\n"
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
        "/join" => {
            let room_id: u32 = rest.parse().ok()?;
            Some(Request::JoinGroup { room_id })
        }
        "/rooms" => Some(Request::ListRooms),
        "/group" => {
            let mut p = rest.splitn(2, ' ');
            let room_id: u32 = p.next()?.parse().ok()?;
            let content = p.next().unwrap_or("").to_string();
            if content.is_empty() { return None; }
            Some(Request::SendGroup { room_id, content })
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
        Response::RoomCreated { room_id, name } => {
            println!("🏠 Group \"{}\" created (id: {})", name, room_id)
        }
        Response::Rooms { rooms } => {
            if rooms.is_empty() {
                println!("📭 No groups exist yet.");
            } else {
                println!("📋 Group list:");
                for r in rooms {
                    println!("   #{} - {} ({} members)", r.id, r.name, r.member_count);
                }
            }
        }
        Response::Chat { from, room_id, content } => match room_id {
            Some(id) => println!("💬 [group #{}] {}: {}", id, from, content),
            None => println!("✉️  (private) {}: {}", from, content),
        },
    }
}
