use std::fs;
use std::marker::PhantomData;
use std::path::PathBuf;

use serde::{de::DeserializeOwned, Serialize};

use crate::errors::AppResult;

/// انتزاع ذخیره‌سازی، جنریک روی نوع T. برخلاف پروژه‌های قبلی که این
/// تریت روی Vec<T> (لیستی از رکوردها) کار می‌کرد، اینجا کل T یک آبجکت
/// واحد (اینجا Snapshot) است — چون بخش‌های مختلف وضعیت سرور به‌هم
/// وابسته‌اند و باید همیشه با هم و به‌صورت یک‌جا ذخیره/بازیابی شوند.
pub trait Storage<T> {
    fn load(&self) -> AppResult<T>;
    fn save(&self, data: &T) -> AppResult<()>;
}

pub struct JsonStorage<T> {
    path: PathBuf,
    _marker: PhantomData<T>,
}

impl<T> JsonStorage<T> {
    pub fn new(path: PathBuf) -> Self {
        JsonStorage { path, _marker: PhantomData }
    }
}

impl<T> Storage<T> for JsonStorage<T>
where
    T: Default + Serialize + DeserializeOwned,
{
    fn load(&self) -> AppResult<T> {
        if !self.path.exists() {
            return Ok(T::default());
        }
        let content = fs::read_to_string(&self.path)?;
        if content.trim().is_empty() {
            return Ok(T::default());
        }
        let data: T = serde_json::from_str(&content)?;
        Ok(data)
    }

    fn save(&self, data: &T) -> AppResult<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(data)?;
        fs::write(&self.path, content)?;
        Ok(())
    }
}
