//! ضبط و پخش پیام صوتی. این ماژول فقط توسط کلاینت استفاده می‌شود
//! (سرور هرگز مستقیماً با میکروفون/بلندگو کار نمی‌کند)، اما برای
//! سادگی ساختار پروژه در همان کتابخانه‌ی مشترک قرار گرفته است.
//!
//! نکته‌ی مهم: توابع این ماژول کاملاً sync و blocking هستند (نه async)
//! چون stream های cpal معمولاً روی پلتفرم‌های مختلف Send نیستند و باید
//! از ابتدا تا انتها روی یک ترد ساخته و مصرف شوند. برای همین، هر جا این
//! توابع از کلاینت (که async است) صدا زده می‌شوند، باید داخل
//! tokio::task::spawn_blocking اجرا شوند تا runtime را بلاک نکنند.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// از میکروفون پیش‌فرض سیستم به مدت `seconds` ثانیه ضبط می‌کند و نتیجه
/// را به‌صورت یک فایل WAV در مسیر `path` ذخیره می‌کند.
pub fn record_to_wav(path: &Path, seconds: u32) -> Result<(), String> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| "No input (microphone) device found".to_string())?;

    let supported_config = device
        .default_input_config()
        .map_err(|e| format!("Could not get default input config: {}", e))?;
    let sample_format = supported_config.sample_format();
    let stream_config: cpal::StreamConfig = supported_config.into();
    let sample_rate = stream_config.sample_rate.0;
    let channels = stream_config.channels;

    let samples: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
    let err_fn = |err: cpal::StreamError| eprintln!("⚠️  Audio input stream error: {}", err);

    let stream = match sample_format {
        cpal::SampleFormat::F32 => {
            let samples = samples.clone();
            device.build_input_stream(
                &stream_config,
                move |data: &[f32], _| samples.lock().unwrap().extend_from_slice(data),
                err_fn,
                None,
            )
        }
        cpal::SampleFormat::I16 => {
            let samples = samples.clone();
            device.build_input_stream(
                &stream_config,
                move |data: &[i16], _| {
                    let mut buf = samples.lock().unwrap();
                    buf.extend(data.iter().map(|&s| s as f32 / i16::MAX as f32));
                },
                err_fn,
                None,
            )
        }
        other => return Err(format!("Unsupported input sample format: {:?}", other)),
    }
    .map_err(|e| format!("Could not build input stream: {}", e))?;

    stream.play().map_err(|e| format!("Could not start recording: {}", e))?;
    std::thread::sleep(Duration::from_secs(seconds as u64));
    drop(stream); // ضبط را متوقف می‌کند

    let collected = samples.lock().unwrap().clone();
    if collected.is_empty() {
        return Err("No audio was captured (is a microphone connected?)".to_string());
    }
    write_wav(path, &collected, sample_rate, channels)
}

fn write_wav(path: &Path, samples: &[f32], sample_rate: u32, channels: u16) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer =
        hound::WavWriter::create(path, spec).map_err(|e| format!("Could not create WAV file: {}", e))?;
    for &s in samples {
        writer.write_sample(s).map_err(|e| format!("Could not write sample: {}", e))?;
    }
    writer.finalize().map_err(|e| format!("Could not finalize WAV file: {}", e))?;
    Ok(())
}

/// یک فایل WAV را روی بلندگوی پیش‌فرض سیستم پخش می‌کند و تا پایان پخش
/// صبر می‌کند.
pub fn play_wav(path: &Path) -> Result<(), String> {
    let mut reader = hound::WavReader::open(path).map_err(|e| format!("Could not open WAV file: {}", e))?;
    let spec = reader.spec();

    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().filter_map(Result::ok).collect(),
        hound::SampleFormat::Int => reader
            .samples::<i16>()
            .filter_map(Result::ok)
            .map(|s| s as f32 / i16::MAX as f32)
            .collect(),
    };
    if samples.is_empty() {
        return Err("The WAV file contains no audio samples".to_string());
    }

    let duration_secs = if spec.sample_rate > 0 && spec.channels > 0 {
        samples.len() as f32 / (spec.sample_rate as f32 * spec.channels as f32)
    } else {
        0.0
    };

    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "No output (speaker) device found".to_string())?;
    let stream_config = cpal::StreamConfig {
        channels: spec.channels,
        sample_rate: cpal::SampleRate(spec.sample_rate),
        buffer_size: cpal::BufferSize::Default,
    };

    let samples = Arc::new(samples);
    let position = Arc::new(Mutex::new(0usize));
    let err_fn = |err: cpal::StreamError| eprintln!("⚠️  Audio output stream error: {}", err);

    let stream = {
        let samples = samples.clone();
        let position = position.clone();
        device.build_output_stream(
            &stream_config,
            move |data: &mut [f32], _| {
                let mut pos = position.lock().unwrap();
                for sample in data.iter_mut() {
                    *sample = samples.get(*pos).copied().unwrap_or(0.0);
                    *pos += 1;
                }
            },
            err_fn,
            None,
        )
    }
    .map_err(|e| format!("Could not build output stream: {}", e))?;

    stream.play().map_err(|e| format!("Could not start playback: {}", e))?;
    // کمی بیشتر از مدت واقعی صبر می‌کنیم تا بافر خروجی هم کامل تخلیه شود.
    std::thread::sleep(Duration::from_secs_f32(duration_secs + 0.3));
    drop(stream);

    Ok(())
}
