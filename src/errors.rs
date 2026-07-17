use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("This username is already taken")]
    UsernameTaken,

    #[error("Invalid username or password")]
    InvalidCredentials,

    #[error("You must log in first")]
    NotLoggedIn,

    #[error("No room found with id {0}")]
    RoomNotFound(u32),

    #[error("User \"{0}\" not found or not currently online")]
    UserUnavailable(String),

    #[error("You are not a member of this group")]
    NotAMember,
}

pub type AppResult<T> = Result<T, AppError>;
