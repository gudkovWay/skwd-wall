use std::sync::Arc;
use std::sync::atomic::Ordering;

use iced::Rectangle;

use crate::contracts::preview::{STILL_HEIGHT, STILL_WIDTH, TIER_STILL, Upload, UploadQueue};
use crate::domain::library::catalog::WallpaperKind;
use crate::frontend::scene::layout::{CardCorners, Mode};
use crate::rendering::scene::{UNFRAMED_RECT, WEDGE};

use super::layout_helpers::{CardSpec, vis_range};
use super::model::{RebuildCtx, RebuildSinks, SceneCore};

/// Where the wheel turns: right of the screen, so every sector opens to the left.
const PIVOT_X: f32 = 1.06;
const PIVOT_Y: f32 = 0.5;
/// Part of a half circle the fan covers.
pub(super) const FAN: f32 = 0.86;
/// Part of the fan the selected wallpaper takes; the rest is split between its neighbours.
pub(super) const HERO: f32 = 0.46;
/// Neighbours shown on each side of the selected wallpaper.
pub(super) fn neighbours(visible_count: usize, count: usize) -> usize {
    visible_count.saturating_sub(1).div_ceil(2).clamp(1, 6).min(count.saturating_sub(1).max(1))
}

/// Sectors of the wheel around the selected index, farthest first so it can be drawn last.
///
/// Each entry is the wallpaper index and the centre angle in radians; the widest sector belongs to
/// the selected wallpaper, the rest are equal slices fanned out to both sides.
pub(super) fn sectors(current: usize, count: usize, per_side: usize) -> Vec<(usize, f32, f32)> {
    let half = std::f32::consts::PI * FAN * 0.5;
    let hero_span = half * 2.0 * HERO;
    let side_span = ((half * 2.0) - hero_span) / (2.0 * per_side.max(1) as f32);
    let mut out = Vec::with_capacity(2 * per_side + 1);
    for step in (1..=per_side).rev() {
        if current >= step {
            out.push((
                current - step,
                std::f32::consts::PI - hero_span * 0.5 - side_span * (step as f32 - 0.5),
                side_span,
            ));
        }
        if current + step < count {
            out.push((
                current + step,
                std::f32::consts::PI + hero_span * 0.5 + side_span * (step as f32 - 0.5),
                side_span,
            ));
        }
    }
    out.push((current, std::f32::consts::PI, hero_span));
    out
}

/// The best still the picker can show for an item: the original file for a picture, the workshop
/// preview for a Wallpaper Engine scene, and the rendered thumbnail otherwise (a video frame is not
/// something the picker can decode).
fn still_source(item: &crate::domain::library::catalog::Wallpaper) -> Option<String> {
    match item.kind {
        WallpaperKind::Static if !item.path.is_empty() => Some(item.path.clone()),
        WallpaperKind::We if !item.video_file.is_empty() => Some(item.video_file.clone()),
        WallpaperKind::We if item.preview.ends_with(".jpg") || item.preview.ends_with(".png") => {
            Some(item.preview.clone())
        }
        WallpaperKind::Video if !item.path.is_empty() => Some(item.path.clone()),
        _ if !item.thumb.is_empty() => Some(item.thumb.clone()),
        _ => None,
    }
}

impl SceneCore {
    /// Sectors of one wheel: the selected wallpaper fills the middle and the neighbours fan out
    /// around a pivot right of the screen. Every card is a full-screen quad cut to its own angle by
    /// the shader (see the WEDGE flag), so the pictures stay whole instead of being squeezed into
    /// the sector.
    pub(super) fn rebuild_wheel(
        &mut self,
        ctx: &mut RebuildCtx<'_>,
        sinks: &mut RebuildSinks<'_>,
        entrance: f32,
    ) -> Option<Rectangle> {
        let (vw, vh) = self.viewport;
        let count = ctx.filtered.len();
        if count == 0 {
            self.vis_lo = 0;
            self.vis_hi = 0;
            return None;
        }
        self.current = self.current.min(count - 1);
        self.sync_still_hero(ctx);
        let per_side = neighbours(self.sp.visible_count, count);
        let lo = self.current.saturating_sub(per_side);
        let hi = (self.current + per_side).min(count - 1);
        let (vlo, vhi) = vis_range(Some((lo as i64, hi as i64)), self.current, count);
        (self.vis_lo, self.vis_hi) = (vlo, vhi);

        let apex = (vw * PIVOT_X, vh * PIVOT_Y);
        let corners = CardCorners { sizes: [0.0; 4], cut: false };
        self.card.filter_cache.clear();
        for (idx, centre, span) in sectors(self.current, count, per_side) {
            let is_current = idx == self.current;
            let opacity = if is_current { entrance } else { entrance * 0.92 };
            if opacity <= 0.01 {
                continue;
            }
            let store_idx = ctx.filtered[idx] as usize;
            let (mut body, _hit) = self.place_card(
                ctx,
                sinks.wanted,
                sinks.chrome,
                &CardSpec {
                    filtered_idx: idx,
                    store_idx,
                    cx: vw * 0.5,
                    cy: vh * 0.5,
                    hw: vw * 0.5,
                    hh: vh * 0.5,
                    skew: 0.0,
                    edge_tilt: 0.0,
                    corners,
                    hex: false,
                    view: 0,
                    chrome_radius: 0.0,
                    opacity,
                    chrome_opacity: 0.0,
                    body_inset: 0.0,
                    near_ok: true,
                },
            );
            let item = &ctx.catalog.items[store_idx];
            let (tex_w, tex_h) = if self.still_slot == Some(store_idx) {
                (STILL_WIDTH as f32, STILL_HEIGHT as f32)
            } else if item.width > 0 && item.height > 0 {
                (item.width as f32, item.height as f32)
            } else {
                (16.0, 9.0)
            };
            let (co, cs) = crate::frontend::scene::layout::cover_crop(vw, vh, tex_w, tex_h);
            body.crop = [co[0], co[1], cs[0], cs[1]];
            body.params[0] = 0.0;
            body.params[1] = 0.0;
            body.params[3] = 1.0;
            body.radii = [0.0; 4];
            body.border = [0.0; 4];
            body.tint = [0.0, 0.0, 0.0, if is_current { 0.0 } else { 0.12 }];
            body.misc[3] |= WEDGE | UNFRAMED_RECT;
            body.quad_l = [apex.0, apex.1, centre - span * 0.5, centre + span * 0.5];
            body.quad_a = [1.0, 0.0, 0.0, 0.0];
            sinks.instances.push(body);
        }
        if self.mode == Mode::Wheel {
            self.card.filter_cache.clear();
        }
        Some(self.screen_frame())
    }

    /// Keeps one full-size still of the selected wallpaper in the still texture.
    ///
    /// The atlases hold 640x360 previews, which is right for a card and mush for a wallpaper across
    /// the whole screen, so the hero is decoded from the original file instead. The decode runs on
    /// its own thread; until it lands the hero samples the atlas (a little soft, never black), and
    /// a file that cannot be decoded falls back to the atlas for good.
    fn sync_still_hero(&mut self, ctx: &mut RebuildCtx<'_>) {
        let hero = ctx.filtered[self.current] as usize;
        let ready = self.still_ready.load(Ordering::Acquire);
        if ready == usize::MAX {
            self.still_failed = self.still_pending.take();
            self.still_ready.store(0, Ordering::Release);
        }
        if ready == hero + 1 {
            self.still_slot = Some(hero);
            self.still_pending = None;
        } else if self.still_slot != Some(hero) {
            self.still_slot = None;
        }
        let item = &ctx.catalog.items[hero];
        let source = still_source(item);
        let decode = source.is_some()
            && self.still_slot.is_none()
            && self.still_pending != Some(hero)
            && self.still_failed != Some(hero);
        let Some(path) = source.filter(|_| decode) else {
            return;
        };
        self.still_pending = Some(hero);
        let ready_flag = Arc::clone(&self.still_ready);
        let uploads: UploadQueue = ctx.uploads.clone();
        std::thread::spawn(move || {
            let ok = crate::infrastructure::still::decode_cover(&path)
                .map(|data| {
                    uploads.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(
                        Upload {
                            tier: TIER_STILL,
                            layer: 0,
                            x: 0,
                            y: 0,
                            w: STILL_WIDTH,
                            h: STILL_HEIGHT,
                            compressed: false,
                            data,
                            recycle: None,
                        },
                    );
                })
                .is_some();
            ready_flag.store(if ok { hero + 1 } else { usize::MAX }, Ordering::Release);
        });
    }
}

#[cfg(test)]
#[path = "view_wheel_tests.rs"]
mod tests;
