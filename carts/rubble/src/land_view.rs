//! Drawing what stands behind the cells in the open country.

use crate::game::*;
use crate::sim::*;
use crate::yard::*;
use lumen_sdk::*;

impl Game {
    /// Walls, what hangs on them, and trees far off: whatever is in sight.
    pub(crate) fn draw_backs(&self, run: &Run, cx: i32, cy: i32) {
        let to_screen = Xform::translate(-cx as f32, -cy as f32);
        let seen = |x: i32, y: i32, w: i32, h: i32| x < cx + W && x + w > cx && y < cy + H && y + h > cy;
        for b in run.world.floors().flat_map(|f| &f.backs) {
            match *b {
                Back::Wall(wall, x, y, w, h, gable) if seen(x, y - gable, w, h + gable) => {
                    let (x0, y0, x1, y1) = (x as f32, y as f32, (x + w) as f32, (y + h) as f32);
                    let shape = [[x0, y0], [(x0 + x1) / 2.0, y0 - gable as f32], [x1, y0], [x1, y1], [x0, y1]];
                    image(self.land.wall(wall)).draw_poly(&shape, &to_screen, 0xFFFFFFFF, TEX_REPEAT);
                }
                Back::Scene(Scene::Sails, x, y) if seen(x - 46, y - 46, 92, 92) => {
                    let sail = &self.land.sail;
                    for k in 0..4 {
                        let turn = self.t as f32 * 0.008 + k as f32 * std::f32::consts::FRAC_PI_2;
                        let m = Xform::translate(-4.0, -(sail.h as f32)).rotate(turn).then_translate((x - cx) as f32, (y - cy) as f32);
                        image(sail).draw_xf(&m, 0xFFFFFFFF, 0);
                    }
                }
                Back::Scene(s, x, y) => {
                    if let Some(p) = self.land.scene(s).filter(|p| seen(x - p.w / 2, y - p.h, p.w, p.h)) {
                        image(p).draw(x - p.w / 2 - cx, y - p.h - cy, 0);
                    }
                }
                Back::Wall(..) => {}
            }
        }
    }
}
