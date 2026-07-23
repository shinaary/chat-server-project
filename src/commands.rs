use std::sync::Arc;
use tokio::sync::mpsc;

use crate::auth::{generate_salt, hash_password};
use crate::errors::AppError;
use crate::models::{Room, RoomKind, StoredMessage, UserRecord};
use crate::protocol::{Request, Response, RoomInfo};
use crate::state::AppState;

/// حداکثر تعداد پیامی که با یک درخواست RoomHistory برگردانده می‌شود،
/// تا خروجی کلاینت بیش از حد طولانی نشود.
const HISTORY_LIMIT: usize = 20;

pub async fn handle_request(
    req: Request,
    state: &Arc<AppState>,
    current_user: &mut Option<String>,
    my_tx: &mpsc::Sender<String>,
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

/// ورود کاربر. این تابع async است چون پس از ورود موفق، اگر پیام خصوصی
/// معلقی برای این کاربر ذخیره شده باشد (از زمانی که آفلاین بوده)، همان
/// لحظه برایش تحویل داده می‌شود.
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

    // تحویل پیام‌های خصوصیِ معلق (از زمانی که این کاربر آفلاین بوده)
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

    // پیام در تاریخچه‌ی این اتاق هم ذخیره می‌شود تا کاربرانی که بعداً
    // عضو می‌شوند یا دوباره وصل می‌شوند بتوانند با /history آن را ببینند.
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

/// اگر گیرنده آنلاین باشد، پیام بلادرنگ تحویل داده می‌شود؛ در غیر این
/// صورت در صف pending_dm ذخیره می‌شود و هنگام ورود بعدی او تحویل داده
/// خواهد شد (به‌جای رد شدن ساده مثل فاز ۲).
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

fn err(e: AppError) -> Response {
    Response::Error { message: e.to_string() }
}
