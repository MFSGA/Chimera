use crate::utils::help::TrayIconSize;
use chimera_paths::PathResolver;
use chimera_rpc_protocol::values::TrayIcon;
use std::{borrow::Cow, io::Cursor, path::PathBuf, sync::LazyLock};

pub(crate) fn icon_path(config_dir: &std::path::Path, mode: &str) -> PathBuf {
    config_dir.join("icons").join(format!("{mode}.png"))
}

pub(crate) fn tray_icons_path(paths: &PathResolver, mode: &str) -> PathBuf {
    let config = paths.app_config_dir();
    icon_path(config.as_std_path(), mode)
}

/// Which bundled logo the tray shows in the normal state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalLogo {
    /// For a dark bar.
    White,
    /// For a light bar.
    Black,
}

// The full-color Chimera logo is shared with the widget and the icon picker.
// Tint its silhouette only for the two bundled normal tray variants.
static WHITE_NORMAL: LazyLock<Vec<u8>> = LazyLock::new(|| normal_logo(255));
static BLACK_NORMAL: LazyLock<Vec<u8>> = LazyLock::new(|| normal_logo(0));
const WHITE_NORMAL_CACHE: &str = "tray_normal_white.png";
const BLACK_NORMAL_CACHE: &str = "tray_normal_black.png";

fn normal_logo(value: u8) -> Vec<u8> {
    let original = raw_bytes(&TrayIcon::Normal);
    let mut png = Cursor::new(Vec::new());
    let result = image::load_from_memory(original).and_then(|image| {
        let mut pixels = image.into_rgba8();
        for pixel in pixels.pixels_mut() {
            pixel.0[..3].fill(value);
        }
        pixels.write_to(&mut png, image::ImageFormat::Png)
    });
    if let Err(error) = result {
        tracing::warn!(%error, "failed to render normal tray logo");
        return original.to_vec();
    }
    png.into_inner()
}

pub fn raw_bytes(mode: &TrayIcon) -> &'static [u8] {
    match mode {
        TrayIcon::Normal | TrayIcon::Tun | TrayIcon::SystemProxy | TrayIcon::TransparentProxy => {
            include_bytes!("../../../icons/32x32.png")
        }
    }
}

#[tracing_attributes::instrument(skip(paths))]
pub fn get_raw_icon<'n>(paths: &PathResolver, mode: TrayIcon) -> Cow<'n, [u8]> {
    let path = tray_icons_path(paths, mode.as_str());
    if !path.exists() {
        return Cow::Borrowed(raw_bytes(&mode));
    }
    match std::fs::read(path) {
        Ok(bytes) if valid_png(&bytes) => Cow::Owned(bytes),
        Ok(_) => Cow::Borrowed(raw_bytes(&mode)),
        Err(e) => {
            tracing::error!("failed to read icon file: {:?}", e);
            Cow::Borrowed(raw_bytes(&mode))
        }
    }
}

pub(crate) fn valid_png(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])
        && tauri::image::Image::from_bytes(bytes).is_ok()
}

#[tracing_attributes::instrument(skip(paths))]
fn resize_image(paths: &PathResolver, mode: TrayIcon, size: TrayIconSize) -> anyhow::Result<()> {
    let raw_icon: Cow<[u8]> = get_raw_icon(paths, mode);
    cache_resized(paths, &raw_icon, &format!("tray_{mode}.png"), size)
}

/// Resizes `raw_icon` to `size` into the icon cache as `file_name`.
fn cache_resized(
    paths: &PathResolver,
    raw_icon: &[u8],
    file_name: &str,
    size: TrayIconSize,
) -> anyhow::Result<()> {
    let icon = match crate::utils::help::resize_tray_image(raw_icon, size) {
        Ok(icon) => icon,
        Err(e) => {
            tracing::error!("failed to resize icon: {:?}", e);
            raw_icon.to_vec()
        }
    };
    let cache_dir = paths.cache_dir().join("icons");
    std::fs::create_dir_all(&cache_dir)?;
    std::fs::write(cache_dir.join(file_name), icon)?;
    Ok(())
}

// TODO: migrate to async fn
#[tracing_attributes::instrument(skip(paths))]
pub fn resize_images(paths: &PathResolver, scale_factor: f64) {
    let size = TrayIconSize::current(scale_factor);
    for item in TrayIcon::all_supported() {
        crate::log_err!(resize_image(paths, *item, size));
    }
    crate::log_err!(cache_resized(
        paths,
        &WHITE_NORMAL,
        WHITE_NORMAL_CACHE,
        size
    ));
    crate::log_err!(cache_resized(
        paths,
        &BLACK_NORMAL,
        BLACK_NORMAL_CACHE,
        size
    ));
}

/// Resizes the cached icons after a window's scale changed. On Windows this
/// only asks the taskbar for its slot again, so a window on another display
/// does not size the icons for that display.
pub fn on_scale_factor_changed(paths: &PathResolver, scale_factor: f64) {
    resize_images(paths, scale_factor);
}

pub fn get_icon(paths: &PathResolver, mode: &TrayIcon) -> Vec<u8> {
    cached_icon(paths, &format!("tray_{mode}.png"))
        .unwrap_or_else(|| get_raw_icon(paths, *mode).into_owned())
}

/// A stored normal icon always takes precedence over the bar's appearance.
pub fn tray_icon(paths: &PathResolver, mode: TrayIcon, logo: NormalLogo) -> Vec<u8> {
    if mode != TrayIcon::Normal || tray_icons_path(paths, mode.as_str()).exists() {
        return get_icon(paths, &mode);
    }
    let (file_name, bundled) = match logo {
        NormalLogo::Black => (BLACK_NORMAL_CACHE, &BLACK_NORMAL),
        NormalLogo::White => (WHITE_NORMAL_CACHE, &WHITE_NORMAL),
    };
    cached_icon(paths, file_name).unwrap_or_else(|| bundled.to_vec())
}

fn cached_icon(paths: &PathResolver, file_name: &str) -> Option<Vec<u8>> {
    let cache_file = paths.cache_dir().join("icons").join(file_name);
    std::fs::read(cache_file)
        .ok()
        .filter(|bytes| valid_png(bytes))
}

fn refresh_icon(paths: &PathResolver, mode: TrayIcon, scale_factor: f64) -> anyhow::Result<()> {
    resize_image(paths, mode, TrayIconSize::current(scale_factor))
}

/// Store the selected file as a PNG, or restore the bundled icon.
pub fn set_icon(
    paths: &PathResolver,
    mode: TrayIcon,
    path: Option<PathBuf>,
    scale_factor: f64,
) -> anyhow::Result<()> {
    let target = tray_icons_path(paths, mode.as_str());
    match path {
        Some(path) => {
            let image = image::open(path)?;
            std::fs::create_dir_all(target.parent().expect("icon path has a parent"))?;
            image.save_with_format(target, image::ImageFormat::Png)?;
        }
        None => match std::fs::remove_file(target) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        },
    }
    refresh_icon(paths, mode, scale_factor)
}

/// Store an encoded icon as PNG and refresh the tray's resized cache.
pub fn set_icon_from_bytes(
    paths: &PathResolver,
    mode: TrayIcon,
    bytes: &[u8],
    scale_factor: f64,
) -> anyhow::Result<()> {
    let image = image::load_from_memory(bytes)?;
    let path = tray_icons_path(paths, mode.as_str());
    std::fs::create_dir_all(path.parent().expect("icon path has a parent"))?;
    image.save_with_format(path, image::ImageFormat::Png)?;
    refresh_icon(paths, mode, scale_factor)
}

pub fn check_icon(bytes: &[u8]) -> anyhow::Result<()> {
    tauri::image::Image::from_bytes(bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_black_logo_replaces_only_the_bundled_normal_icon() {
        let temp = tempfile::tempdir().unwrap();
        let root = camino::Utf8PathBuf::from_path_buf(temp.path().to_path_buf()).unwrap();
        let paths = PathResolver::with_base_dirs(root.join("config"), root.join("data"));
        let mode = TrayIcon::Normal;
        let original = image::load_from_memory(raw_bytes(&mode))
            .unwrap()
            .into_rgba8();
        for (logo, value) in [(NormalLogo::Black, 0), (NormalLogo::White, 255)] {
            let icon = image::load_from_memory(&tray_icon(&paths, mode, logo))
                .unwrap()
                .into_rgba8();
            assert_eq!(icon.dimensions(), original.dimensions());
            for (a, b) in original.pixels().zip(icon.pixels()) {
                assert_eq!(b.0, [value, value, value, a.0[3]]);
            }
        }
        assert_eq!(
            tray_icon(&paths, TrayIcon::Tun, NormalLogo::Black),
            raw_bytes(&TrayIcon::Tun)
        );

        resize_images(&paths, 1.0);
        let black = tray_icon(&paths, mode, NormalLogo::Black);
        let white = tray_icon(&paths, mode, NormalLogo::White);
        assert_ne!(black, white);
        set_icon_from_bytes(&paths, mode, raw_bytes(&mode), 1.0).unwrap();
        let custom = get_icon(&paths, &mode);
        assert_ne!(black, custom);
        assert_eq!(tray_icon(&paths, mode, NormalLogo::Black), custom);
        assert_eq!(tray_icon(&paths, mode, NormalLogo::White), custom);
        set_icon(&paths, mode, None, 1.0).unwrap();
        assert_eq!(tray_icon(&paths, mode, NormalLogo::Black), black);
    }

    #[test]
    fn file_selection_and_reset_refresh_the_tray_cache() {
        let temp = tempfile::tempdir().unwrap();
        let root = camino::Utf8PathBuf::from_path_buf(temp.path().to_path_buf()).unwrap();
        let paths = PathResolver::with_base_dirs(root.join("config"), root.join("data"));
        let mode = TrayIcon::Tun;
        let source = root.join("source.png");
        std::fs::write(&source, include_bytes!("../../../icons/128x128.png")).unwrap();
        set_icon(&paths, mode, Some(source.into_std_path_buf()), 2.0).unwrap();
        assert!(tray_icons_path(&paths, mode.as_str()).exists());
        assert_eq!(
            image::load_from_memory(&get_icon(&paths, &mode))
                .unwrap()
                .width(),
            TrayIconSize::current(2.0).canvas
        );
        set_icon(&paths, mode, None, 1.0).unwrap();
        assert!(!tray_icons_path(&paths, mode.as_str()).exists());
        assert_eq!(get_raw_icon(&paths, mode).as_ref(), raw_bytes(&mode));
        assert_eq!(
            image::load_from_memory(&get_icon(&paths, &mode))
                .unwrap()
                .width(),
            TrayIconSize::current(1.0).canvas
        );
        set_icon(&paths, mode, None, 1.0).unwrap();
    }

    #[test]
    fn stored_tray_icon_is_resized_to_scale_and_invalid_upload_preserves_it() {
        let temp = tempfile::tempdir().unwrap();
        let root = camino::Utf8PathBuf::from_path_buf(temp.path().to_path_buf()).unwrap();
        let paths = PathResolver::with_base_dirs(root.join("config"), root.join("data"));
        let mode = TrayIcon::Tun;
        let stored = include_bytes!("../../../icons/128x128.png");
        set_icon_from_bytes(&paths, mode, stored, 2.0).unwrap();
        let before = get_raw_icon(&paths, mode).into_owned();
        let cached = get_icon(&paths, &mode);
        assert_eq!(
            image::load_from_memory(&cached).unwrap().width(),
            TrayIconSize::current(2.0).canvas
        );
        assert_eq!(
            image::load_from_memory(&cached).unwrap().height(),
            TrayIconSize::current(2.0).canvas
        );
        check_icon(&cached).unwrap();
        assert!(set_icon_from_bytes(&paths, mode, b"invalid", 2.0).is_err());
        assert_eq!(get_raw_icon(&paths, mode).as_ref(), before);
        resize_images(&paths, 1.0);
        assert_eq!(
            image::load_from_memory(&get_icon(&paths, &mode))
                .unwrap()
                .width(),
            TrayIconSize::current(1.0).canvas
        );
    }

    #[test]
    fn reads_mode_specific_file_and_falls_back_for_missing_or_invalid_png() {
        let temp = tempfile::tempdir().unwrap();
        let config = camino::Utf8PathBuf::from_path_buf(temp.path().join("config")).unwrap();
        let paths = PathResolver::with_base_dirs(config.clone(), config.join("data"));
        assert_eq!(
            get_raw_icon(&paths, TrayIcon::Normal).as_ref(),
            raw_bytes(&TrayIcon::Normal)
        );
        assert!(
            !config.exists(),
            "read-only lookup must not create config directories"
        );
        let stored = include_bytes!("../../../icons/128x128.png");
        let path = tray_icons_path(&paths, "tun");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, stored).unwrap();
        assert_eq!(get_raw_icon(&paths, TrayIcon::Tun).as_ref(), stored);
        assert_eq!(
            get_raw_icon(&paths, TrayIcon::Normal).as_ref(),
            raw_bytes(&TrayIcon::Normal)
        );
        std::fs::write(path, b"not an image").unwrap();
        assert_eq!(
            get_raw_icon(&paths, TrayIcon::Tun).as_ref(),
            raw_bytes(&TrayIcon::Tun)
        );
    }
}
