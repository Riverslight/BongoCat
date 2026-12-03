//! Project the desktop cursor into a direction from the cat's face.

use super::RuntimeRenderer;
use crate::{CursorPosition, CursorSample, CursorViewport, NormalizedCursorPosition};
use bongocat_render::CanvasInfo;
use std::time::Duration;

#[derive(Clone, Copy)]
pub(super) struct ScreenGaze {
    pointer: CursorPosition,
    viewport: CursorViewport,
}

impl RuntimeRenderer {
    pub(crate) fn update_screen_gaze(
        &mut self,
        viewport: Option<CursorViewport>,
        sample: Option<CursorSample>,
        now: Duration,
    ) {
        let Some(sample) = sample else {
            self.gaze_sample = None;
            self.gaze_smoother = Default::default();
            self.screen_gaze = None;
            return;
        };
        // A captured cursor can have a different virtual position for the mouse paw.
        let physical_sample = CursorSample {
            position: sample.pointer,
            ..sample
        };
        if self.gaze_sample != Some(physical_sample) {
            self.gaze_smoother.set_target(physical_sample, now);
            self.gaze_sample = Some(physical_sample);
        }
        self.gaze_smoother.advance(now);
        self.screen_gaze = viewport
            .zip(self.gaze_smoother.position())
            .map(|(viewport, pointer)| ScreenGaze { pointer, viewport });
    }
}

impl ScreenGaze {
    pub(super) fn normalized(
        self,
        canvas: CanvasInfo,
        origin: Option<[u16; 2]>,
        mirror: bool,
    ) -> Option<NormalizedCursorPosition> {
        let [origin_x, origin_y] = origin.unwrap_or([500, 500]);
        let mirror_sign = if mirror { -1.0 } else { 1.0 };
        let center_offset_x = (f64::from(origin_x) / 1000.0 - 0.5) * mirror_sign;
        let center_offset_y = f64::from(origin_y) / 1000.0 - 0.5;
        let canvas_width = f64::from(canvas.width);
        let canvas_height = f64::from(canvas.height);
        let scale = (self.viewport.width / canvas_width).min(self.viewport.height / canvas_height);
        let width = canvas_width * scale;
        let height = canvas_height * scale;
        let anchor_x = self.viewport.origin.x + self.viewport.width * 0.5 + width * center_offset_x;
        let anchor_y =
            self.viewport.origin.y + self.viewport.height * 0.5 + height * center_offset_y;
        // Cubism input follows the existing left-positive, up-positive convention.
        let dx = (anchor_x - self.pointer.x) * mirror_sign;
        let dy = anchor_y - self.pointer.y;
        // Use one denominator for both axes so diagonals preserve their direction.
        let shorter_side = width.min(height);
        let distance = dx.hypot(dy);
        let scale = if origin.is_some() {
            // A registered face reaches a pronounced pose even on a small overlay.
            distance.hypot(shorter_side * 0.25)
        } else {
            distance + shorter_side * 0.5
        };
        if width <= 0.0 || height <= 0.0 || !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        let x = (dx / scale) as f32;
        let y = (dy / scale) as f32;
        Some(NormalizedCursorPosition { x, y, z: -x * y })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANVAS: CanvasInfo = CanvasInfo {
        width: 400.0,
        height: 200.0,
        origin_x: 200.0,
        origin_y: 100.0,
        pixels_per_unit: 100.0,
    };

    #[test]
    fn gaze_uses_centered_canvas_and_reflects_the_anchor_when_mirrored() {
        let viewport = CursorViewport {
            origin: CursorPosition {
                x: -1500.0,
                y: -100.0,
            },
            width: 800.0,
            height: 600.0,
        };
        let anchor = Some([250, 250]);
        for (mirror, x) in [(false, -1300.0), (true, -900.0)] {
            let at_anchor = ScreenGaze {
                pointer: CursorPosition { x, y: 100.0 },
                viewport,
            };
            assert_eq!(
                at_anchor.normalized(CANVAS, anchor, mirror),
                Some(NormalizedCursorPosition::default())
            );
            let below_right = ScreenGaze {
                pointer: CursorPosition {
                    x: x + 100.0,
                    y: 200.0,
                },
                ..at_anchor
            };
            let gaze = below_right.normalized(CANVAS, anchor, mirror).unwrap();
            assert!(gaze.y < 0.0);
            assert_eq!(gaze.x, if mirror { -gaze.y } else { gaze.y });
        }
    }
}
