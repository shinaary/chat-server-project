use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
        #[error("This username is already registered.")]
    UsernameTaken,

    #[error("Invalid username or password.")]
    InvalidCredentials,

    #[error("You must log in first.")]
    NotLoggedIn,

    #[error("Room with ID {0} was not found.")]
    RoomNotFound(u32),

    #[error("User '{0}' was not found or is currently offline.")]
    UserUnavailable(String),

    #[error("You are not a member of this chat.")]
    NotAMember,

    #[error("You do not have permission to send messages in this channel.")]
    PermissionDenied,

    #[error("Only the channel owner can perform this operation.")]
    OwnerOnly,

    #[error("User '{0}' must join this channel first.")]
    NotAMemberYet(String),

}

pub type AppResult<T> = Result<T, AppError>;
