//! The selected wallpaper at screen size.
//!
//! The picker's card atlases hold preview-sized thumbnails (640x360), which is plenty for a card
//! but mush when a mode shows one wallpaper across the whole monitor. This decodes the original
//! picture, or one frame of a video (a Wallpaper Engine scene with a video file included), covered
//! and resized to the still-texture size.

use std::process::{Command, Stdio};

use crate::contracts::preview::{STILL_HEIGHT, STILL_WIDTH};

const VIDEO_EXTENSIONS: [&str; 5] = ["mp4", "webm", "mkv", "mov", "m4v"];

fn extension(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, ext)| ext)
}

fn is_video(path: &str) -> bool {
    let ext = extension(path);
    VIDEO_EXTENSIONS.iter().any(|known| ext.eq_ignore_ascii_case(known))
}

/// The wallpaper as RGBA8 at the still-texture size, centre-covered.
///
/// Videos are sampled a second in, so an intro card or a fade does not become the still. Anything
/// that cannot be decoded returns `None`, and the caller keeps the atlas look instead of a black
/// card.
pub fn decode_cover(path: &str) -> Option<Vec<u8>> {
    if is_video(path) { video_frame(path) } else { picture(path) }
}

fn picture(path: &str) -> Option<Vec<u8>> {
    let image = image::open(path).ok()?;
    let fitted =
        image.resize_to_fill(STILL_WIDTH, STILL_HEIGHT, image::imageops::FilterType::Lanczos3);
    Some(fitted.to_rgba8().into_raw())
}

fn video_frame(path: &str) -> Option<Vec<u8>> {
    let filter = format!(
        "scale={STILL_WIDTH}:{STILL_HEIGHT}:force_original_aspect_ratio=increase,\
         crop={STILL_WIDTH}:{STILL_HEIGHT}"
    );
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-ss", "1", "-i", path, "-frames:v", "1", "-vf", &filter])
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let expected = (STILL_WIDTH * STILL_HEIGHT * 4) as usize;
    (output.status.success() && output.stdout.len() == expected).then_some(output.stdout)
}
