use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use cosmic::widget::image::Handle;

#[derive(Clone, PartialEq, Eq)]
struct CacheKey {
    url: String,
    modified: Option<SystemTime>,
    size: Option<u64>,
    is_file: bool,
}

type Cache = Mutex<Option<(CacheKey, Result<Handle, String>)>>;

static CACHE: OnceLock<Cache> = OnceLock::new();

pub fn path_from_url(value: &str) -> Result<PathBuf, String> {
    let url = url::Url::parse(value).map_err(|error| error.to_string())?;
    if url.scheme() != "file" {
        return Err("The selected image must be a local file.".into());
    }
    url.to_file_path()
        .map_err(|()| "The selected image path is not valid.".into())
}

pub fn selected_path(value: &str) -> Option<PathBuf> {
    path_from_url(value).ok()
}

pub fn decode(path: &Path) -> Result<Handle, String> {
    let mut reader = image::ImageReader::open(path)
        .map_err(|error| format!("{}: {error}", path.display()))?
        .with_guessed_format()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 << 20);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|error| format!("{}: {error}", path.display()))?
        .thumbnail(128, 128)
        .into_rgba8();
    let (width, height) = image.dimensions();
    Ok(Handle::from_rgba(width, height, image.into_raw()))
}

pub fn load(value: &str) -> Option<Handle> {
    if !value.starts_with("file:") {
        return None;
    }
    let path = match path_from_url(value) {
        Ok(path) => path,
        Err(error) => {
            tracing::warn!("invalid custom panel icon URL: {error}");
            return None;
        }
    };
    let metadata = std::fs::metadata(&path).ok();
    let key = CacheKey {
        url: value.to_owned(),
        modified: metadata
            .as_ref()
            .and_then(|metadata| metadata.modified().ok()),
        size: metadata.as_ref().map(std::fs::Metadata::len),
        is_file: metadata.as_ref().is_some_and(std::fs::Metadata::is_file),
    };
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(cache) = cache.lock() {
        if let Some((cached_key, result)) = cache.as_ref() {
            if cached_key == &key {
                return result.clone().ok();
            }
        }
    }

    let result = match metadata {
        Some(metadata) if metadata.is_file() => decode(&path),
        Some(_) => Err(format!("{} is not a file.", path.display())),
        None => Err(format!("{} could not be found.", path.display())),
    };
    if let Err(error) = &result {
        tracing::warn!("could not load custom panel icon: {error}");
    }
    if let Ok(mut cache) = cache.lock() {
        *cache = Some((key, result.clone()));
    }
    result.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_urls_resolve_to_local_paths() {
        let path = std::env::temp_dir().join("start-menu-icon.png");
        let url = url::Url::from_file_path(&path).unwrap();
        assert_eq!(path_from_url(url.as_str()).unwrap(), path);
        assert!(path_from_url("https://example.com/icon.png").is_err());
    }

    #[test]
    fn image_files_decode_to_a_bounded_handle() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("icon.png");
        image::RgbaImage::from_pixel(256, 128, image::Rgba([255, 0, 0, 255]))
            .save(&path)
            .unwrap();

        let Handle::Rgba { width, height, .. } = decode(&path).unwrap() else {
            panic!("decoded panel icons should be stored as bounded RGBA pixels");
        };
        assert!(width <= 128 && height <= 128);
    }

    #[test]
    fn invalid_images_return_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("not-an-image.png");
        std::fs::write(&path, b"not an image").unwrap();
        assert!(decode(&path).is_err());
    }
}
