//! The level grid and the geometry everything else is built on: ray casts
//! (for walls, hitscan and line of sight), sliding collision and the
//! flow field enemies follow. Pure code, tested natively.

pub const WALL_HULL: u8 = 1;
pub const WALL_PIPES: u8 = 2;
pub const WALL_CONSOLE: u8 = 3;
pub const WALL_HAZARD: u8 = 4;
pub const WALL_VIEWPORT: u8 = 5;
pub const WALL_LIFT: u8 = 6;
pub const WALL_CRATE: u8 = 7;
pub const WALL_RACK: u8 = 8;
pub const WALL_TYPES: usize = 8;

pub const FLOOR_PLAIN: u8 = 0;
pub const FLOOR_GRATE: u8 = 1;
pub const FLOOR_PAD: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thing {
    Drone,
    Crawler,
    Warden,
    Medkit,
    Shells,
    Cells,
    Scattergun,
    Rifle,
}

impl Thing {
    pub fn is_mob(self) -> bool {
        matches!(self, Thing::Drone | Thing::Crawler | Thing::Warden)
    }
}

pub struct LevelDef {
    pub name: &'static str,
    /// Starting view direction, radians (0 = east, pi/2 = south).
    pub angle: f32,
    /// The lift only works once every warden is down.
    pub gate: bool,
    pub rows: &'static [&'static str],
}

#[derive(Debug)]
pub struct Level {
    pub w: usize,
    pub h: usize,
    /// 0 = open, otherwise a wall texture (1..=WALL_TYPES).
    pub walls: Vec<u8>,
    pub floors: Vec<u8>,
    pub start: (f32, f32),
    pub spawns: Vec<(Thing, f32, f32)>,
}

impl Level {
    pub fn parse(def: &LevelDef) -> Result<Level, String> {
        let h = def.rows.len();
        let w = def.rows.first().map_or(0, |r| r.len());
        let mut lv = Level { w, h, walls: vec![0; w * h], floors: vec![0; w * h], start: (0.0, 0.0), spawns: Vec::new() };
        let mut starts = 0;
        for (y, row) in def.rows.iter().enumerate() {
            if row.len() != w {
                return Err(format!("{}: row {y} is {} wide, not {w}", def.name, row.len()));
            }
            for (x, c) in row.bytes().enumerate() {
                let i = y * w + x;
                let at = (x as f32 + 0.5, y as f32 + 0.5);
                let wall = match c {
                    b'#' => WALL_HULL,
                    b'%' => WALL_PIPES,
                    b'=' => WALL_CONSOLE,
                    b'@' => WALL_HAZARD,
                    b'+' => WALL_VIEWPORT,
                    b'E' => WALL_LIFT,
                    b'&' => WALL_CRATE,
                    b'$' => WALL_RACK,
                    _ => 0,
                };
                lv.walls[i] = wall;
                let thing = match c {
                    b'.' => None,
                    b'~' => {
                        lv.floors[i] = FLOOR_GRATE;
                        None
                    }
                    b'X' => {
                        lv.floors[i] = FLOOR_PAD;
                        None
                    }
                    b'P' => {
                        lv.start = at;
                        starts += 1;
                        None
                    }
                    b'd' => Some(Thing::Drone),
                    b'c' => Some(Thing::Crawler),
                    b'W' => Some(Thing::Warden),
                    b'h' => Some(Thing::Medkit),
                    b'a' => Some(Thing::Shells),
                    b'b' => Some(Thing::Cells),
                    b'S' => Some(Thing::Scattergun),
                    b'R' => Some(Thing::Rifle),
                    _ if wall != 0 => None,
                    _ => return Err(format!("{}: unknown cell '{}' at {x},{y}", def.name, c as char)),
                };
                if let Some(t) = thing {
                    lv.spawns.push((t, at.0, at.1));
                }
                let edge = x == 0 || y == 0 || x == w - 1 || y == h - 1;
                if edge && wall == 0 {
                    return Err(format!("{}: open cell on the border at {x},{y}", def.name));
                }
            }
        }
        if starts != 1 {
            return Err(format!("{}: {starts} start cells (want 1)", def.name));
        }
        Ok(lv)
    }

    pub fn wall(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return WALL_HULL;
        }
        self.walls[y as usize * self.w + x as usize]
    }

    pub fn floor(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return FLOOR_PLAIN;
        }
        self.floors[y as usize * self.w + x as usize]
    }

    pub fn solid(&self, x: f32, y: f32) -> bool {
        self.wall(x.floor() as i32, y.floor() as i32) != 0
    }

    /// Whether a circle of radius `r` at (x, y) overlaps a wall cell.
    pub fn blocked(&self, x: f32, y: f32, r: f32) -> bool {
        let (x0, x1) = ((x - r).floor() as i32, (x + r).floor() as i32);
        let (y0, y1) = ((y - r).floor() as i32, (y + r).floor() as i32);
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                if self.wall(cx, cy) != 0 {
                    // Closest point of the cell to the centre.
                    let px = x.clamp(cx as f32, cx as f32 + 1.0);
                    let py = y.clamp(cy as f32, cy as f32 + 1.0);
                    if (px - x) * (px - x) + (py - y) * (py - y) < r * r {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Move a circle by (dx, dy), sliding along walls. Large moves are split
    /// so nothing tunnels through a wall.
    pub fn slide(&self, mut x: f32, mut y: f32, dx: f32, dy: f32, r: f32) -> (f32, f32) {
        let steps = ((dx.abs().max(dy.abs()) / (r * 0.5)).ceil() as i32).max(1);
        let (sx, sy) = (dx / steps as f32, dy / steps as f32);
        for _ in 0..steps {
            if !self.blocked(x + sx, y, r) {
                x += sx;
            }
            if !self.blocked(x, y + sy, r) {
                y += sy;
            }
        }
        (x, y)
    }

    /// March a ray from (x, y) along (dx, dy) to the first wall. Distances
    /// are in units of the direction vector, so a camera ray (dir + plane * k)
    /// gives the perpendicular distance that avoids fisheye.
    pub fn cast(&self, x: f32, y: f32, dx: f32, dy: f32) -> Hit {
        let (mut mx, mut my) = (x.floor() as i32, y.floor() as i32);
        let ddx = if dx == 0.0 { f32::MAX } else { (1.0 / dx).abs() };
        let ddy = if dy == 0.0 { f32::MAX } else { (1.0 / dy).abs() };
        let (stx, mut sdx) = if dx < 0.0 { (-1, (x - mx as f32) * ddx) } else { (1, (mx as f32 + 1.0 - x) * ddx) };
        let (sty, mut sdy) = if dy < 0.0 { (-1, (y - my as f32) * ddy) } else { (1, (my as f32 + 1.0 - y) * ddy) };
        let limit = (self.w + self.h) * 2;
        let mut side;
        for _ in 0..limit {
            if sdx < sdy {
                sdx += ddx;
                mx += stx;
                side = 0;
            } else {
                sdy += ddy;
                my += sty;
                side = 1;
            }
            let t = self.wall(mx, my);
            if t != 0 {
                let dist = if side == 0 { sdx - ddx } else { sdy - ddy };
                let mut u = if side == 0 { y + dist * dy } else { x + dist * dx };
                u -= u.floor();
                // Mirror so textures read left-to-right on every face.
                if (side == 0 && dx < 0.0) || (side == 1 && dy > 0.0) {
                    u = 1.0 - u;
                }
                return Hit { dist, side, cell: (mx, my), tex: t, u };
            }
        }
        Hit { dist: 1e6, side: 0, cell: (mx, my), tex: WALL_HULL, u: 0.0 }
    }

    /// Whether nothing solid lies between two points.
    pub fn sees(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        let (dx, dy) = (x1 - x0, y1 - y0);
        if dx == 0.0 && dy == 0.0 {
            return true;
        }
        self.cast(x0, y0, dx, dy).dist >= 1.0
    }

    /// Steps from every open cell to (tx, ty), walking in four directions;
    /// `u16::MAX` where it can't be reached.
    pub fn flow(&self, tx: i32, ty: i32, out: &mut Vec<u16>) {
        out.clear();
        out.resize(self.w * self.h, u16::MAX);
        if self.wall(tx, ty) != 0 {
            return;
        }
        let mut queue = std::collections::VecDeque::new();
        out[ty as usize * self.w + tx as usize] = 0;
        queue.push_back((tx, ty));
        while let Some((x, y)) = queue.pop_front() {
            let d = out[y as usize * self.w + x as usize];
            for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if self.wall(nx, ny) == 0 {
                    let i = ny as usize * self.w + nx as usize;
                    if out[i] == u16::MAX {
                        out[i] = d + 1;
                        queue.push_back((nx, ny));
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub dist: f32,
    /// 0: an east/west face, 1: a north/south face.
    pub side: u8,
    pub cell: (i32, i32),
    pub tex: u8,
    /// Where along the face the ray hit, 0..1.
    pub u: f32,
}

/// Distance along a ray (unit direction) to where it enters a circle, if it does.
pub fn ray_circle(ox: f32, oy: f32, dx: f32, dy: f32, cx: f32, cy: f32, r: f32) -> Option<f32> {
    let (lx, ly) = (cx - ox, cy - oy);
    let along = lx * dx + ly * dy;
    if along < 0.0 {
        return None;
    }
    let off2 = lx * lx + ly * ly - along * along;
    if off2 > r * r {
        return None;
    }
    Some(along - (r * r - off2).sqrt())
}

/// The three decks. Legend: `#` hull, `%` pipes, `=` consoles, `@` hazard
/// stripes, `+` viewports, `$` server racks, `&` crates, `E` the lift door
/// (all walls); `.` floor, `~` grating, `X` lift pad (the exit); `P` start;
/// `d` drone, `c` crawler, `W` warden; `h` medkit, `a` shells, `b` cells,
/// `S` scattergun, `R` arc rifle.
pub const LEVELS: [LevelDef; 3] = [
    LevelDef {
        name: "DECK 1: DOCKING RING",
        angle: core::f32::consts::FRAC_PI_2,
        gate: false,
        rows: &[
        "################################",
        "#......#++++++#.......#........#",
        "#..P...#......#...c...#....h...#",
        "#......#......#.......#........#",
        "#......#......##.....##........#",
        "###..###...........d...........#",
        "#......#......##.....##........#",
        "#..a...#......#.......####..####",
        "#......#..c...#..&.&..#........#",
        "###..###......#.......#...d....#",
        "#............S#..&.&..#........#",
        "#.....&.......#.......#........#",
        "#..&..&...d...####.####........#",
        "#.............#.......#####..###",
        "####..#########.......#........#",
        "#......%......=...d...=...c....#",
        "#......%......=.......=........#",
        "#..h...%......###...###....a...#",
        "#......%........#...#..........#",
        "#..c...%........#...#.....#@@@@#",
        "#...............#.c.#......XXXE#",
        "#......%%%%.....#...#.....#@@@@#",
        "#.........b.....#..............#",
        "################################",
        ],
    },
    LevelDef {
        name: "DECK 2: REACTOR SPINE",
        angle: core::f32::consts::FRAC_PI_2,
        gate: false,
        rows: &[
        "################################",
        "#.....%.......%%%%%.....%......#",
        "#..P..%...d...%...%..c..%...b..#",
        "#.....%.......%.R.%.....%......#",
        "#.....%.......%...%.....%......#",
        "##..###...........%%%%..%%..####",
        "#......@@@..@@@................#",
        "#.c....@.......@..d...@@@@@@..h#",
        "#......@..~~~..@......@....@...#",
        "#......@..~$~..@...c..@.d..@...#",
        "#..a...@..~~~..@......@....@...#",
        "#......@.......@......@@..@@.c.#",
        "####.###@@@..@@@...............#",
        "#...........................d..#",
        "#.==.==.==.####..####.%%%%%..%%#",
        "#..........#.......#..%...%....#",
        "#.c...h....#...c...#..%.b.%..a.#",
        "#..........#.......#..%...%....#",
        "#.==.==.==.##.....##..%%.%%....#",
        "#........d..........c..........#",
        "######.###########..#####@..@###",
        "#..........a.....#..#.d..@XX@###",
        "#.......c........#.......@EE@###",
        "################################",
        ],
    },
    LevelDef {
        name: "DECK 3: THE CORE",
        angle: core::f32::consts::FRAC_PI_2,
        gate: true,
        rows: &[
        "################################",
        "#++++++#.......$$$$$.......#####",
        "#......#...d...$...$...c...#...#",
        "#..P...#.......$.h.$.......#.a.#",
        "#......#.......$...$.......#...#",
        "#......###.$$$$$...$$$$$.###...#",
        "#..b.....................d.....#",
        "####..####.@@@@@@.@@@@@@.####.##",
        "#.........@...........@........#",
        "#..c.....@.............@...c...#",
        "#........@...==...==...@.......#",
        "#..h.....@.............@....b..#",
        "#...........d...W...d..........#",
        "#..a.....@.............@.......#",
        "#........@...==...==...@...d...#",
        "#..c.....@.............@.......#",
        "#.........@...........@........#",
        "####..#####@@@@@..@@@@@.###..###",
        "#.........%.............%......#",
        "#..d......%...c.....c...%...h..#",
        "#.........%%%%%....%%%%%%@..@..#",
        "#.......................#@XX@..#",
        "#....a..................#@EE@..#",
        "################################",
        ],
    },
];
