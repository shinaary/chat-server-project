use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("This username is already taken")]
    UsernameTaken,

    #[error("Invalid username or password")]
    InvalidCredentials,

    #[error("You must log in first")]
    NotLoggedIn,

    #[error("Room with id {0} not found")]
    RoomNotFound(u32),

    #[error("User \"{0}\" not found")]
    UserUnavailable(String),

    #[error("You are not a member of this room")]
    NotAMember,

    #[error("You are not allowed to post in this channel")]
    PermissionDenied,

    #[error("Only the channel owner can perform this action")]
    OwnerOnly,

    #[error("User \"{0}\" must join this channel first")]
    NotAMemberYet(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Serde(#[from] serde_json::Error),
}

pub type AppResult<T> = Result<T, AppError>;
