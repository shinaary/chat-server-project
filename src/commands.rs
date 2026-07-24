use std::sync::Arc;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use tokio::sync::mpsc;

use crate::auth::{generate_salt, hash_password};
use crate::errors::AppError;
use crate::models::{Room, RoomKind, StoredMessage, UserRecord};
use crate::protocol::{FileTarget, Request, Response, RoomInfo, FILE_CHUNK_SIZE, MAX_FILE_SIZE_BYTES};
use crate::state::AppState;
use crate::transfer::PendingUpload;

const HISTORY_LIMIT: usize = 20;

pub async fn handle_request(
    req: Request,
    state: &Arc<AppState>,
    current_user: &mut Option<String>,
    my_tx: &mpsc::Sender<String>,
    active_upload: &mut Option<PendingUpload>,
) -> Response {
    match req {
        Request::Register { username, password } => handle_register(state, username, password),
        Request::Login { username, password } => {
            handle_login(state, current_user, my_tx, username, password).await
        }
        Request::CreateGroup { name } => handle_create_room(state, current_user, name, RoomKind::Group),
        Request::CreateChannel { name } => {
            handle_create_room(state, current_user, name, RoomKind::Channel)
        }
        Request::JoinRoom { room_id } => handle_join_room(state, current_user, room_id),
        Request::ListRooms => handle_list_rooms(state),
        Request::SendRoom { room_id, content } => {
            handle_send_room(state, current_user, room_id, content).await
        }
        Request::SendDirect { to, content } => {
            handle_send_direct(state, current_user, to, content).await
        }
        Request::GrantPost { room_id, username } => {
            handle_grant_post(state, current_user, room_id, username)
        }
        Request::RoomHistory { room_id } => handle_room_history(state, current_user, room_id),

        Request::FileStart { transfer_id, target, filename, total_size } => {
            handle_file_start(state, current_user, active_upload, transfer_id, target, filename, total_size)
        }
        Request::FileChunk { transfer_id, data_base64 } => {
            handle_file_chunk(current_user, active_upload, transfer_id, data_base64)
        }
        Request::FileEnd { transfer_id } => {
            handle_file_end(state, current_user, active_upload, transfer_id).await
        }
    }
}

fn handle_register(state: &Arc<AppState>, username: String, password: String) -> Response {
    if username.trim().is_empty() || password.is_empty() {
        return Response::Error { message: "Username and password cannot be empty".into() };
    }

    let mut users = state.users.write().unwrap();
    if users.contains_key(&username) {
        return err(AppError::UsernameTaken);
    }

    let salt = generate_salt();
    let password_hash = hash_password(&password, &salt);
    users.insert(
        username.clone(),
        UserRecord { username: username.clone(), password_hash, salt },
    );

    Response::Ok { message: format!("Registered \"{}\" successfully. You can now log in.", username) }
}

async fn handle_login(
    state: &Arc<AppState>,
    current_user: &mut Option<String>,
    my_tx: &mpsc::Sender<String>,
    username: String,
    password: String,
) -> Response {
    let hash_matches = {
        let users = state.users.read().unwrap();
        match users.get(&username) {
            Some(record) => hash_password(&password, &record.salt) == record.password_hash,
            None => false,
        }
    };
    if !hash_matches {
        return err(AppError::InvalidCredentials);
    }

    {
        let mut online = state.online.write().unwrap();
        if online.contains_key(&username) {
            return Response::Error {
                message: "This user is already logged in from another session".into(),
            };
        }
        online.insert(username.clone(), my_tx.clone());
    }

    *current_user = Some(username.clone());

    let queued = state.pending_dm.write().unwrap().remove(&username);
    if let Some(messages) = queued {
        for m in messages {
            let payload = Response::Chat { from: m.from, room_id: None, content: m.content };
            let json = serde_json::to_string(&payload).unwrap_or_default();
            let _ = my_tx.send(json).await;
        }
    }

    Response::Ok { message: format!("Welcome, {}!", username) }
}

fn handle_create_room(
    state: &Arc<AppState>,
    current_user: &Option<String>,
    name: String,
    kind: RoomKind,
) -> Response {
    let Some(username) = current_user else { return err(AppError::NotLoggedIn) };
    if name.trim().is_empty() {
        return Response::Error { message: "Room name cannot be empty".into() };
    }

    let id = {
        let mut next_id = state.next_room_id.write().unwrap();
        let id = *next_id;
        *next_id += 1;
        id
    };

    let posters = match kind {
        RoomKind::Channel => vec![username.clone()],
        RoomKind::Group => Vec::new(),
    };

    let room = Room {
        id,
        name: name.clone(),
        kind,
        owner: username.clone(),
        members: vec![username.clone()],
        posters,
    };
    state.rooms.write().unwrap().insert(id, room);
    Response::RoomCreated { room_id: id, name, kind }
}

fn handle_join_room(state: &Arc<AppState>, current_user: &Option<String>, room_id: u32) -> Response {
    let Some(username) = current_user else { return err(AppError::NotLoggedIn) };
    let mut rooms = state.rooms.write().unwrap();
    let Some(room) = rooms.get_mut(&room_id) else { return err(AppError::RoomNotFound(room_id)) };

    if !room.members.iter().any(|m| m == username) {
        room.members.push(username.clone());
    }
    Response::Ok { message: format!("Joined {} \"{}\".", room.kind, room.name) }
}

fn handle_list_rooms(state: &Arc<AppState>) -> Response {
    let rooms = state.rooms.read().unwrap();
    let list = rooms
        .values()
        .map(|r| RoomInfo {
            id: r.id,
            name: r.name.clone(),
            kind: r.kind,
            owner: r.owner.clone(),
            member_count: r.members.len(),
        })
        .collect();
    Response::Rooms { rooms: list }
}

async fn handle_send_room(
    state: &Arc<AppState>,
    current_user: &Option<String>,
    room_id: u32,
    content: String,
) -> Response {
    let Some(username) = current_user else { return err(AppError::NotLoggedIn) };

    let recipients: Vec<mpsc::Sender<String>> = {
        let rooms = state.rooms.read().unwrap();
        let Some(room) = rooms.get(&room_id) else { return err(AppError::RoomNotFound(room_id)) };

        if !room.members.iter().any(|m| m == username) {
            return err(AppError::NotAMember);
        }
        if !room.can_post(username) {
            return err(AppError::PermissionDenied);
        }

        let online = state.online.read().unwrap();
        room.members
            .iter()
            .filter(|m| *m != username)
            .filter_map(|m| online.get(m).cloned())
            .collect()
    };

    {
        let mut history = state.room_messages.write().unwrap();
        let entry = history.entry(room_id).or_default();
        entry.push(StoredMessage::now(username.clone(), content.clone()));
        if entry.len() > 200 {
            let excess = entry.len() - 200;
            entry.drain(0..excess);
        }
    }

    let payload = Response::Chat { from: username.clone(), room_id: Some(room_id), content };
    let json = serde_json::to_string(&payload).unwrap_or_default();
    for tx in recipients {
        let _ = tx.send(json.clone()).await;
    }

    Response::Ok { message: "Message sent.".into() }
}

async fn handle_send_direct(
    state: &Arc<AppState>,
    current_user: &Option<String>,
    to: String,
    content: String,
) -> Response {
    let Some(username) = current_user else { return err(AppError::NotLoggedIn) };

    if !state.users.read().unwrap().contains_key(&to) {
        return err(AppError::UserUnavailable(to));
    }

    let target_tx = { state.online.read().unwrap().get(&to).cloned() };

    match target_tx {
        Some(tx) => {
            let payload = Response::Chat { from: username.clone(), room_id: None, content };
            let json = serde_json::to_string(&payload).unwrap_or_default();
            let _ = tx.send(json).await;
            Response::Ok { message: "Direct message sent.".into() }
        }
        None => {
            let stored = StoredMessage::now(username.clone(), content);
            state.pending_dm.write().unwrap().entry(to.clone()).or_default().push(stored);
            Response::Ok { message: format!("\"{}\" is offline; message queued for delivery.", to) }
        }
    }
}

fn handle_grant_post(
    state: &Arc<AppState>,
    current_user: &Option<String>,
    room_id: u32,
    target_username: String,
) -> Response {
    let Some(username) = current_user else { return err(AppError::NotLoggedIn) };
    let mut rooms = state.rooms.write().unwrap();
    let Some(room) = rooms.get_mut(&room_id) else { return err(AppError::RoomNotFound(room_id)) };

    if room.kind != RoomKind::Channel {
        return Response::Error { message: "This operation is only valid for channels".into() };
    }
    if &room.owner != username {
        return err(AppError::OwnerOnly);
    }
    if !room.members.iter().any(|m| m == &target_username) {
        return err(AppError::NotAMemberYet(target_username));
    }
    if !room.posters.contains(&target_username) {
        room.posters.push(target_username.clone());
    }

    Response::Ok {
        message: format!("\"{}\" can now post in channel \"{}\".", target_username, room.name),
    }
}

fn handle_room_history(state: &Arc<AppState>, current_user: &Option<String>, room_id: u32) -> Response {
    let Some(username) = current_user else { return err(AppError::NotLoggedIn) };

    {
        let rooms = state.rooms.read().unwrap();
        let Some(room) = rooms.get(&room_id) else { return err(AppError::RoomNotFound(room_id)) };
        if !room.members.iter().any(|m| m == username) {
            return err(AppError::NotAMember);
        }
    }

    let history = state.room_messages.read().unwrap();
    let messages = history
        .get(&room_id)
        .map(|m| {
            let start = m.len().saturating_sub(HISTORY_LIMIT);
            m[start..].to_vec()
        })
        .unwrap_or_default();

    Response::History { room_id, messages }
}

/// شروع یک انتقال فایل. مقصد (گروه/کانال یا کاربر) از همین حالا اعتبارسنجی
/// می‌شود تا اگر مجوز نداری، اصلاً وقتت را صرف فرستادن تکه‌ها نکنی.
fn handle_file_start(
    state: &Arc<AppState>,
    current_user: &Option<String>,
    active_upload: &mut Option<PendingUpload>,
    transfer_id: u32,
    target: FileTarget,
    filename: String,
    total_size: u64,
) -> Response {
    let Some(username) = current_user else { return err(AppError::NotLoggedIn) };

    if total_size > MAX_FILE_SIZE_BYTES {
        return Response::Error {
            message: format!("File too large: max allowed size is {} MB", MAX_FILE_SIZE_BYTES / (1024 * 1024)),
        };
    }
    if active_upload.is_some() {
        return Response::Error {
            message: "Another file transfer is already in progress on this connection".into(),
        };
    }

    match &target {
        FileTarget::Room(room_id) => {
            let rooms = state.rooms.read().unwrap();
            let Some(room) = rooms.get(room_id) else { return err(AppError::RoomNotFound(*room_id)) };
            if !room.members.iter().any(|m| m == username) {
                return err(AppError::NotAMember);
            }
            if !room.can_post(username) {
                return err(AppError::PermissionDenied);
            }
        }
        FileTarget::User(to) => {
            if !state.users.read().unwrap().contains_key(to) {
                return err(AppError::UserUnavailable(to.clone()));
            }
        }
    }

    *active_upload = Some(PendingUpload {
        transfer_id,
        filename,
        target,
        buffer: Vec::with_capacity(total_size.min(1_000_000) as usize),
        total_size,
    });

    Response::Ok { message: format!("File transfer {} started; send chunks now.", transfer_id) }
}

fn handle_file_chunk(
    current_user: &Option<String>,
    active_upload: &mut Option<PendingUpload>,
    transfer_id: u32,
    data_base64: String,
) -> Response {
    if current_user.is_none() {
        return err(AppError::NotLoggedIn);
    }
    let Some(upload) = active_upload else {
        return Response::Error { message: "No active file transfer; send FileStart first".into() };
    };
    if upload.transfer_id != transfer_id {
        return Response::Error { message: "Unknown transfer id".into() };
    }

    let bytes = match STANDARD.decode(data_base64.as_bytes()) {
        Ok(b) => b,
        Err(_) => return Response::Error { message: "Invalid chunk data".into() },
    };
    upload.buffer.extend_from_slice(&bytes);

    if upload.buffer.len() as u64 > upload.total_size {
        *active_upload = None;
        return Response::Error { message: "Received more data than declared; transfer aborted".into() };
    }

    Response::Ok {
        message: format!("Chunk received ({}/{} bytes)", upload.buffer.len(), upload.total_size),
    }
}

/// پایان انتقال: بایت‌ها را که کامل شدن تأیید می‌کند، سپس همان بایت‌ها را
/// دوباره به تکه‌های تازه تقسیم و به گیرنده(های) آنلاین push می‌کند.
/// اگر هیچ گیرنده‌ای آنلاین نباشد، فایل تحویل داده نمی‌شود — این یک
/// محدودیت شناخته‌شده است (برخلاف DM متنی که در فاز ۴ در صف می‌ماند).
async fn handle_file_end(
    state: &Arc<AppState>,
    current_user: &Option<String>,
    active_upload: &mut Option<PendingUpload>,
    transfer_id: u32,
) -> Response {
    let Some(username) = current_user else { return err(AppError::NotLoggedIn) };

    let Some(upload) = active_upload.take() else {
        return Response::Error { message: "No active file transfer to finish".into() };
    };
    if upload.transfer_id != transfer_id {
        *active_upload = Some(upload);
        return Response::Error { message: "Unknown transfer id".into() };
    }
    if upload.buffer.len() as u64 != upload.total_size {
        return Response::Error {
            message: format!(
                "Incomplete transfer: received {} of {} bytes",
                upload.buffer.len(),
                upload.total_size
            ),
        };
    }

    let recipients: Vec<mpsc::Sender<String>> = match &upload.target {
        FileTarget::Room(room_id) => {
            let rooms = state.rooms.read().unwrap();
            let online = state.online.read().unwrap();
            rooms
                .get(room_id)
                .map(|room| {
                    room.members
                        .iter()
                        .filter(|m| *m != username)
                        .filter_map(|m| online.get(m).cloned())
                        .collect()
                })
                .unwrap_or_default()
        }
        FileTarget::User(to) => {
            let online = state.online.read().unwrap();
            online.get(to).cloned().into_iter().collect()
        }
    };

    if recipients.is_empty() {
        return Response::Ok {
            message: format!(
                "File \"{}\" uploaded, but recipient(s) are currently offline; it was not delivered.",
                upload.filename
            ),
        };
    }

    let room_id = match upload.target {
        FileTarget::Room(id) => Some(id),
        FileTarget::User(_) => None,
    };

    let start_payload = Response::FileIncomingStart {
        transfer_id: upload.transfer_id,
        from: username.clone(),
        filename: upload.filename.clone(),
        total_size: upload.total_size,
        room_id,
    };
    let start_json = serde_json::to_string(&start_payload).unwrap_or_default();

    let chunk_jsons: Vec<String> = upload
        .buffer
        .chunks(FILE_CHUNK_SIZE)
        .map(|chunk| {
            let payload = Response::FileChunk { transfer_id: upload.transfer_id, data_base64: STANDARD.encode(chunk) };
            serde_json::to_string(&payload).unwrap_or_default()
        })
        .collect();

    let end_payload = Response::FileIncomingEnd { transfer_id: upload.transfer_id };
    let end_json = serde_json::to_string(&end_payload).unwrap_or_default();

    let recipient_count = recipients.len();
    for tx in recipients {
        let _ = tx.send(start_json.clone()).await;
        for c in &chunk_jsons {
            let _ = tx.send(c.clone()).await;
        }
        let _ = tx.send(end_json.clone()).await;
    }

    Response::Ok {
        message: format!("File \"{}\" sent to {} recipient(s).", upload.filename, recipient_count),
    }
}

fn err(e: AppError) -> Response {
    Response::Error { message: e.to_string() }
}
