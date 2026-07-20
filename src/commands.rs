use std::sync::Arc;
use tokio::sync::mpsc;

use crate::auth::{generate_salt, hash_password};
use crate::errors::AppError;
use crate::models::{Room, RoomKind, UserRecord};
use crate::protocol::{Request, Response, RoomInfo};
use crate::state::AppState;

/// نقطه‌ی ورودی پردازش هر درخواست. current_user وضعیت ورود همین یک
/// اتصال TCP را نگه می‌دارد (هر اتصال، متغیر محلی خودش را دارد).
pub async fn handle_request(
    req: Request,
    state: &Arc<AppState>,
    current_user: &mut Option<String>,
    my_tx: &mpsc::Sender<String>,
) -> Response {
    match req {
        Request::Register { username, password } => handle_register(state, username, password),
        Request::Login { username, password } => {
            handle_login(state, current_user, my_tx, username, password)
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
    }
}

fn handle_register(state: &Arc<AppState>, username: String, password: String) -> Response {
    if username.trim().is_empty() || password.is_empty() {
        return Response::Error {
           message: "Username and password cannot be empty.".into(),
        };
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

    Response::Ok {
       message: format!("User '{}' registered successfully. Please log in.", username),
    }
}

fn handle_login(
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

    let mut online = state.online.write().unwrap();
    if online.contains_key(&username) {
        return Response::Error {
           message: "This user is already logged in from another session.".into(),
        };
    }
    online.insert(username.clone(), my_tx.clone());
    drop(online);

    *current_user = Some(username.clone());
   Response::Ok {
    message: format!("Welcome, {}!", username)
}
}

fn handle_create_room(
    state: &Arc<AppState>,
    current_user: &Option<String>,
    name: String,
    kind: RoomKind,
) -> Response {
    let Some(username) = current_user else { return err(AppError::NotLoggedIn) };
    if name.trim().is_empty() {
        return Response::Error { message: "Chat name cannot be empty.".into() };
    }

    let id = {
        let mut next_id = state.next_room_id.write().unwrap();
        let id = *next_id;
        *next_id += 1;
        id
    };

    // در کانال، سازنده به‌طور خودکار عضو posters هم هست (مالک همیشه
    // اجازه‌ی ارسال دارد)؛ در گروه، posters اصلاً استفاده نمی‌شود.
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
    Response::Ok { message: format!("You joined the {} '{}'.", room.kind, room.name) }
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

    // فقط داده‌ی لازم را زیر لاک می‌خوانیم و بلافاصله لاک را آزاد می‌کنیم؛
    // ارسال واقعی پیام (که async است) هرگز زیر لاک انجام نمی‌شود.
    let recipients: Vec<mpsc::Sender<String>> = {
        let rooms = state.rooms.read().unwrap();
        let Some(room) = rooms.get(&room_id) else { return err(AppError::RoomNotFound(room_id)) };

        if !room.members.iter().any(|m| m == username) {
            return err(AppError::NotAMember);
        }
        // این خط دقیقاً قابلیت مورد نیاز پروژه را پیاده می‌کند: کاربری
        // که عضو است ولی مجوز ارسال در کانال را ندارد، اینجا با یک
        // خطای صریح رد می‌شود — نه سکوت، نه نادیده گرفتن بی‌صدا.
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

    let payload = Response::Chat { from: username.clone(), room_id: Some(room_id), content };
    let json = serde_json::to_string(&payload).unwrap_or_default();
    for tx in recipients {
        let _ = tx.send(json.clone()).await;
    }

    Response::Ok { message: "Message sent successfully.".into() }
}

async fn handle_send_direct(
    state: &Arc<AppState>,
    current_user: &Option<String>,
    to: String,
    content: String,
) -> Response {
    let Some(username) = current_user else { return err(AppError::NotLoggedIn) };

    let target_tx = {
        let online = state.online.read().unwrap();
        online.get(&to).cloned()
    };
    let Some(target_tx) = target_tx else { return err(AppError::UserUnavailable(to)) };

    let payload = Response::Chat { from: username.clone(), room_id: None, content };
    let json = serde_json::to_string(&payload).unwrap_or_default();
    let _ = target_tx.send(json).await;

    Response::Ok { message: "Private message sent successfully.".into() }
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
        return Response::Error { message: "This operation is only valid for channels.".into() };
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
        message: format!("User '{}' can now send messages in channel '{}'.", target_username, room.name),
    }
}

fn err(e: AppError) -> Response {
    Response::Error { message: e.to_string() }
}
