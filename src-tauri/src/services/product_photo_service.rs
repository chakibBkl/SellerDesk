use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;

use crate::{
    database::Database, error::AppError, models::Product, repositories::ProductRepository,
};

pub const MAX_PHOTO_BYTES: usize = 5 * 1024 * 1024;
const PHOTO_DIRECTORY: &str = "product_photos";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductPhoto {
    pub mime_type: String,
    pub data: Vec<u8>,
}

pub struct ProductPhotoService;

impl ProductPhotoService {
    pub fn save(
        database: &mut Database,
        data_dir: &Path,
        product_id: i64,
        file_name: &str,
        data: Vec<u8>,
    ) -> Result<Product, AppError> {
        validate_id(product_id)?;
        if data.is_empty() {
            return Err(AppError::validation("The selected photo is empty."));
        }
        if data.len() > MAX_PHOTO_BYTES {
            return Err(AppError::validation(
                "The selected photo is too large. Choose an image under 5 MB.",
            ));
        }
        let kind = detect_image_kind(&data)
            .ok_or_else(|| AppError::validation("Only PNG, JPEG and WebP photos are supported."))?;
        let extension = extension_from_name(file_name)?;
        if !kind.accepts_extension(&extension) {
            return Err(AppError::validation(
                "The photo file extension does not match its contents.",
            ));
        }

        let product = ProductRepository::get(&database.connection, product_id)?
            .ok_or_else(|| AppError::not_found("Product"))?;

        let photo_directory = data_dir.join(PHOTO_DIRECTORY);
        fs::create_dir_all(&photo_directory).map_err(|error| {
            AppError::database(format!(
                "Could not create the product photo directory: {error}"
            ))
        })?;

        let file_name = format!(
            "{product_id}-{}.{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0),
            kind.canonical_extension()
        );
        let absolute_path = photo_directory.join(&file_name);
        let relative_path = format!("{PHOTO_DIRECTORY}/{file_name}");

        fs::write(&absolute_path, &data).map_err(|error| {
            AppError::database(format!("Could not save the product photo: {error}"))
        })?;

        let updated = ProductRepository::set_image_path(
            &database.connection,
            product_id,
            Some(&relative_path),
        );
        match updated {
            Ok(true) => {}
            Ok(false) => {
                let _ = fs::remove_file(&absolute_path);
                return Err(AppError::not_found("Product"));
            }
            Err(error) => {
                let _ = fs::remove_file(&absolute_path);
                return Err(error);
            }
        }

        if let Some(old_path) = product.image_path.as_deref() {
            remove_file_if_safe(data_dir, old_path);
        }

        ProductRepository::get(&database.connection, product_id)?
            .ok_or_else(|| AppError::not_found("Product"))
    }

    pub fn remove(
        database: &mut Database,
        data_dir: &Path,
        product_id: i64,
    ) -> Result<Product, AppError> {
        validate_id(product_id)?;
        let product = ProductRepository::get(&database.connection, product_id)?
            .ok_or_else(|| AppError::not_found("Product"))?;
        let Some(old_path) = product.image_path else {
            return Ok(product);
        };

        let changed = ProductRepository::set_image_path(&database.connection, product_id, None)?;
        if !changed {
            return Err(AppError::not_found("Product"));
        }
        remove_file_if_safe(data_dir, &old_path);

        ProductRepository::get(&database.connection, product_id)?
            .ok_or_else(|| AppError::not_found("Product"))
    }

    pub fn load(
        database: &Database,
        data_dir: &Path,
        product_id: i64,
    ) -> Result<Option<ProductPhoto>, AppError> {
        validate_id(product_id)?;
        let product = ProductRepository::get(&database.connection, product_id)?
            .ok_or_else(|| AppError::not_found("Product"))?;
        let Some(relative_path) = product.image_path else {
            return Ok(None);
        };
        let Some(path) = resolve_photo_path(data_dir, &relative_path) else {
            return Ok(None);
        };
        let data = match fs::read(&path) {
            Ok(data) => data,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(AppError::database(format!(
                    "Could not read the product photo: {error}"
                )));
            }
        };
        let Some(kind) = detect_image_kind(&data) else {
            return Ok(None);
        };
        Ok(Some(ProductPhoto {
            mime_type: kind.mime_type().to_owned(),
            data,
        }))
    }

    pub fn load_for_pos(
        database: &Database,
        data_dir: &Path,
        product_id: i64,
    ) -> Result<Option<ProductPhoto>, AppError> {
        validate_id(product_id)?;
        let product = ProductRepository::get(&database.connection, product_id)?
            .ok_or_else(|| AppError::not_found("Product"))?;
        if !product.is_active {
            return Ok(None);
        }
        Self::load(database, data_dir, product_id)
    }
}

#[derive(Clone, Copy)]
enum ImageKind {
    Png,
    Jpeg,
    Webp,
}

impl ImageKind {
    fn mime_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }

    fn canonical_extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
        }
    }

    fn accepts_extension(self, extension: &str) -> bool {
        match self {
            Self::Png => extension == "png",
            Self::Jpeg => extension == "jpg" || extension == "jpeg",
            Self::Webp => extension == "webp",
        }
    }
}

fn detect_image_kind(data: &[u8]) -> Option<ImageKind> {
    if data.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(ImageKind::Png);
    }
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(ImageKind::Jpeg);
    }
    if data.len() >= 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP" {
        return Some(ImageKind::Webp);
    }
    None
}

fn extension_from_name(file_name: &str) -> Result<String, AppError> {
    let extension = Path::new(file_name)
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .ok_or_else(|| {
            AppError::validation("The selected photo must be a PNG, JPEG or WebP file.")
        })?;
    match extension.as_str() {
        "png" | "jpg" | "jpeg" | "webp" => Ok(extension),
        _ => Err(AppError::validation(
            "Only PNG, JPEG and WebP photos are supported.",
        )),
    }
}

fn validate_id(id: i64) -> Result<(), AppError> {
    if id > 0 {
        Ok(())
    } else {
        Err(AppError::validation("Product ID must be positive."))
    }
}

fn resolve_photo_path(data_dir: &Path, relative_path: &str) -> Option<PathBuf> {
    let relative = Path::new(relative_path);
    if relative.is_absolute() {
        return None;
    }
    let mut components = relative.components();
    match components.next()? {
        Component::Normal(component) if component.to_str() == Some(PHOTO_DIRECTORY) => {}
        _ => return None,
    }
    let file_name = components.next()?;
    if !matches!(file_name, Component::Normal(_)) {
        return None;
    }
    if components.next().is_some() {
        return None;
    }
    Some(data_dir.join(relative))
}

fn remove_file_if_safe(data_dir: &Path, relative_path: &str) {
    if let Some(path) = resolve_photo_path(data_dir, relative_path) {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    use super::{MAX_PHOTO_BYTES, ProductPhotoService};
    use crate::{
        database::Database, models::ProductCreateInput, repositories::ProductRepository,
        services::ProductService,
    };

    static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(0);

    struct TemporaryDirectory(PathBuf);

    impl TemporaryDirectory {
        fn new() -> Self {
            let id = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("sellerdesk-photos-{}-{id}", std::process::id()));
            std::fs::create_dir_all(&path).expect("temp directory");
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TemporaryDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn png_bytes() -> Vec<u8> {
        vec![
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D,
        ]
    }

    fn create_product(database: &mut Database) -> crate::models::Product {
        ProductService::create(
            database,
            ProductCreateInput {
                name: "Photo product".into(),
                description: None,
                price: 100,
                purchase_price: 50,
                initial_stock: 2,
                min_stock_threshold: 1,
            },
        )
        .expect("product creates")
    }

    #[test]
    fn saves_loads_replaces_and_removes_a_relative_photo_path() {
        let mut database = Database::in_memory().expect("database initializes");
        let directory = TemporaryDirectory::new();
        let product = create_product(&mut database);

        let saved = ProductPhotoService::save(
            &mut database,
            directory.path(),
            product.id,
            "photo.png",
            png_bytes(),
        )
        .expect("photo saves");
        let relative_path = saved.image_path.expect("photo path");
        assert!(relative_path.starts_with("product_photos/"));
        assert!(!relative_path.contains(".."));
        assert!(directory.path().join(&relative_path).is_file());

        let loaded = ProductPhotoService::load(&database, directory.path(), product.id)
            .expect("photo loads")
            .expect("photo exists");
        assert_eq!(loaded.mime_type, "image/png");
        assert_eq!(loaded.data, png_bytes());
        let pos_loaded = ProductPhotoService::load_for_pos(&database, directory.path(), product.id)
            .expect("active POS photo loads")
            .expect("photo exists in POS");
        assert_eq!(pos_loaded.data, png_bytes());

        let replaced = ProductPhotoService::save(
            &mut database,
            directory.path(),
            product.id,
            "new.jpg",
            vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10],
        )
        .expect("photo replaces");
        let new_path = replaced.image_path.expect("new photo path");
        assert_ne!(new_path, relative_path);
        assert!(!directory.path().join(&relative_path).is_file());
        assert!(directory.path().join(&new_path).is_file());

        let removed = ProductPhotoService::remove(&mut database, directory.path(), product.id)
            .expect("photo removes");
        assert!(removed.image_path.is_none());
        assert!(!directory.path().join(&new_path).is_file());
    }

    #[test]
    fn rejects_unsupported_types_mismatched_extensions_and_oversized_files() {
        let mut database = Database::in_memory().expect("database initializes");
        let directory = TemporaryDirectory::new();
        let product = create_product(&mut database);

        assert_eq!(
            ProductPhotoService::save(
                &mut database,
                directory.path(),
                product.id,
                "photo.exe",
                png_bytes(),
            )
            .unwrap_err()
            .code,
            "INVALID_INPUT"
        );
        assert_eq!(
            ProductPhotoService::save(
                &mut database,
                directory.path(),
                product.id,
                "photo.jpg",
                png_bytes(),
            )
            .unwrap_err()
            .code,
            "INVALID_INPUT"
        );
        assert_eq!(
            ProductPhotoService::save(
                &mut database,
                directory.path(),
                product.id,
                "photo.png",
                vec![0u8; MAX_PHOTO_BYTES + 1],
            )
            .unwrap_err()
            .code,
            "INVALID_INPUT"
        );
    }

    #[test]
    fn missing_photo_file_is_handled_gracefully_and_archive_preserves_path() {
        let mut database = Database::in_memory().expect("database initializes");
        let directory = TemporaryDirectory::new();
        let product = create_product(&mut database);
        let saved = ProductPhotoService::save(
            &mut database,
            directory.path(),
            product.id,
            "photo.png",
            png_bytes(),
        )
        .expect("photo saves");
        let relative_path = saved.image_path.expect("photo path");

        std::fs::remove_file(directory.path().join(&relative_path)).expect("delete file");
        assert!(
            ProductPhotoService::load(&database, directory.path(), product.id)
                .expect("load is graceful")
                .is_none()
        );
        assert!(
            ProductPhotoService::load_for_pos(&database, directory.path(), product.id)
                .expect("missing POS photo is graceful")
                .is_none()
        );

        ProductService::set_active(&mut database, product.id, false).expect("archive");
        let archived = ProductService::get(&database, product.id).expect("archived product");
        assert_eq!(archived.image_path.as_deref(), Some(relative_path.as_str()));
    }

    #[test]
    fn pos_photo_load_uses_persisted_reference_after_database_reopen() {
        let directory = TemporaryDirectory::new();
        let database_path = directory.path().join("sellerdesk.sqlite3");
        let product_id = {
            let mut database = Database::open(&database_path).expect("database initializes");
            let product = create_product(&mut database);
            ProductPhotoService::save(
                &mut database,
                directory.path(),
                product.id,
                "persistent.png",
                png_bytes(),
            )
            .expect("photo saves");
            product.id
        };

        let reopened = Database::open(&database_path).expect("database reopens");
        let photo = ProductPhotoService::load_for_pos(&reopened, directory.path(), product_id)
            .expect("POS photo loads after restart")
            .expect("persisted photo exists");
        assert_eq!(photo.mime_type, "image/png");
        assert_eq!(photo.data, png_bytes());
    }

    #[test]
    fn photo_paths_cannot_escape_the_product_photo_directory() {
        let mut database = Database::in_memory().expect("database initializes");
        let directory = TemporaryDirectory::new();
        let product = create_product(&mut database);

        let saved = ProductPhotoService::save(
            &mut database,
            directory.path(),
            product.id,
            "../../evil.png",
            png_bytes(),
        )
        .expect("generated path is safe");
        let relative_path = saved.image_path.expect("photo path");
        assert!(relative_path.starts_with("product_photos/"));
        assert!(!relative_path.contains(".."));
        assert!(directory.path().join(&relative_path).is_file());

        ProductRepository::set_image_path(&database.connection, product.id, Some("../outside.png"))
            .expect("tampered path is stored");
        assert!(
            ProductPhotoService::load(&database, directory.path(), product.id)
                .expect("tampered path is rejected gracefully")
                .is_none()
        );
    }

    #[test]
    fn photo_path_persists_in_the_database() {
        let mut database = Database::in_memory().expect("database initializes");
        let directory = TemporaryDirectory::new();
        let product = create_product(&mut database);
        let saved = ProductPhotoService::save(
            &mut database,
            directory.path(),
            product.id,
            "photo.png",
            png_bytes(),
        )
        .expect("photo saves");
        let stored: Option<String> = database
            .connection
            .query_row(
                "SELECT image_path FROM products WHERE id = ?1",
                [product.id],
                |row| row.get(0),
            )
            .expect("stored path");
        assert_eq!(stored, saved.image_path);
        assert!(stored.expect("path").starts_with("product_photos/"));
    }
}
