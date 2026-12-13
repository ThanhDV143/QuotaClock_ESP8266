use std::{
    fs::File,
    io::{Cursor, Read},
    sync::Mutex,
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ImageFormat, ImageReader, Limits, codecs::jpeg::JpegEncoder, imageops::FilterType};
use serde::Serialize;
use sysinfo::System;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

const COMPRESSED_LIMIT: u64 = 10 * 1024 * 1024;
const PHOTO_LIMIT: usize = 96 * 1024;

#[derive(Default)]
pub struct Wallpaper(Mutex<Option<Vec<u8>>>);

fn prepare(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    let format = image::guess_format(bytes).map_err(|_| "Choose a valid JPEG or PNG image.")?;
    if !matches!(format, ImageFormat::Jpeg | ImageFormat::Png) {
        return Err("Choose a JPEG or PNG image.");
    }
    let (width, height) = ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .map_err(|_| "Photo dimensions could not be read.")?;
    if width == 0
        || height == 0
        || width > 4096
        || height > 4096
        || u64::from(width) * u64::from(height) > 16_000_000
    {
        return Err("The photo exceeds the 4096 px or 16 megapixel limit.");
    }
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(80 * 1024 * 1024);
    decoder.limits(limits);
    let photo = decoder
        .decode()
        .map_err(|_| "Could not decode the photo.")?
        .resize_to_fill(240, 240, FilterType::Triangle)
        .to_rgb8();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 82)
        .encode_image(&photo)
        .map_err(|_| "Could not prepare the clock photo.")?;
    if jpeg.len() > PHOTO_LIMIT {
        return Err("The prepared JPEG exceeds the supported size.");
    }
    Ok(jpeg)
}

#[tauri::command]
pub async fn import_wallpaper(app: AppHandle) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .add_filter("JPEG or PNG", &["jpg", "jpeg", "png"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = selected.into_path().map_err(|_| "Choose a local file.")?;
        let mut bytes = Vec::new();
        File::open(path)
            .map_err(|_| "The photo could not be opened.")?
            .take(COMPRESSED_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "The photo could not be read.")?;
        if bytes.len() as u64 > COMPRESSED_LIMIT {
            return Err("Choose a photo smaller than 10 MiB.".into());
        }
        let prepared = prepare(&bytes)?;
        let view = format!("data:image/jpeg;base64,{}", STANDARD.encode(&prepared));
        *app.state::<Wallpaper>()
            .0
            .lock()
            .expect("wallpaper store is consistent") = Some(prepared);
        Ok(Some(view))
    })
    .await
    .map_err(|_| "Photo preparation stopped.")?
}

#[tauri::command]
pub async fn export_wallpaper(app: AppHandle) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let data = app
            .state::<Wallpaper>()
            .0
            .lock()
            .expect("wallpaper store is consistent")
            .clone()
            .ok_or("Prepare a wallpaper first.")?;
        let Some(selected) = app
            .dialog()
            .file()
            .add_filter("JPEG", &["jpg"])
            .set_file_name("quotaclock-photo.jpg")
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let path = selected.into_path().map_err(|_| "Choose a local file.")?;
        std::fs::write(path, data).map_err(|_| "The JPEG could not be saved.")?;
        Ok(true)
    })
    .await
    .map_err(|_| "Photo export stopped.")?
}

#[tauri::command]
pub fn clear_wallpaper(wallpaper: State<'_, Wallpaper>) {
    *wallpaper.0.lock().expect("wallpaper store is consistent") = None;
}

#[derive(Serialize)]
pub struct SystemSample {
    cpu: f32,
    memory_used: u64,
    memory_total: u64,
}

#[tauri::command]
pub async fn system_sample() -> Result<SystemSample, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut system = System::new();
        system.refresh_cpu_usage();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL.max(Duration::from_millis(250)));
        system.refresh_cpu_usage();
        system.refresh_memory();
        SystemSample {
            cpu: system.global_cpu_usage(),
            memory_used: system.used_memory(),
            memory_total: system.total_memory(),
        }
    })
    .await
    .map_err(|_| "PC usage could not be sampled.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepares_a_240_square_jpeg_and_rejects_bad_input() {
        let mut png = Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(19, 12)
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let jpeg = prepare(png.get_ref()).unwrap();
        assert_eq!(image::guess_format(&jpeg).unwrap(), ImageFormat::Jpeg);
        assert_eq!(
            ImageReader::new(Cursor::new(&jpeg))
                .with_guessed_format()
                .unwrap()
                .into_dimensions()
                .unwrap(),
            (240, 240)
        );
        assert!(prepare(b"not an image").is_err());
    }
}
