//! Grab the main monitor as a PNG so the snip window can let the user drag a box.
//! The orb is hidden before this runs, so it is not in the picture.
//!
//! The capture crate is Windows-only in this project. On Linux the function
//! returns an error so `cargo check` still works without PipeWire.

#[cfg(target_os = "windows")]
pub fn capture_primary_png() -> Result<Vec<u8>, String> {
    use std::io::Cursor;
    let monitors = xcap::Monitor::all().map_err(|err| format!("Could not list monitors: {err}"))?;
    let monitor = monitors
        .into_iter()
        .find(|monitor| monitor.is_primary().unwrap_or(false))
        .ok_or("No monitor to capture.")?;
    let image = monitor
        .capture_image()
        .map_err(|err| format!("Could not capture the screen: {err}"))?;
    let mut png = Vec::new();
    let mut cursor = Cursor::new(&mut png);
    // `RgbaImage` does not write itself. The PNG encoder does.
    let encoder = image::codecs::png::PngEncoder::new(&mut cursor);
    image::ImageEncoder::write_image(
        encoder,
        image.as_raw(),
        image.width(),
        image.height(),
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|err| format!("Could not encode the capture: {err}"))?;
    Ok(png)
}

#[cfg(not(target_os = "windows"))]
pub fn capture_primary_png() -> Result<Vec<u8>, String> {
    Err("Screen snip is built for Windows.".into())
}
