//! The lighting canvas: one preallocated 320x200 RGB image that effects draw on, and the sample
//! tables that read it at each LED (docs/architecture.md, "Frame loop"). A table is built when a
//! layout changes; per frame, sampling is a lookup.

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 200;

pub type Rgb = [u8; 3];

pub struct Canvas {
    pub px: Box<[Rgb]>,
    /// When not `every`, the pixels painting draws (the ones a sample table reads); the rest keep
    /// what they had.
    wanted: Vec<u32>,
    every: bool,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            px: vec![[0; 3]; WIDTH * HEIGHT].into_boxed_slice(),
            wanted: Vec::new(),
            every: true,
        }
    }
}

impl Canvas {
    /// From now on painting draws only the pixels `samples` reads (`None`, or patches that add up
    /// to half the canvas or more: every pixel). Reuses its buffer, so after the first call with the
    /// most LEDs it no longer allocates.
    pub fn paint_only(&mut self, samples: Option<&Samples>) {
        let few = samples.filter(|s| s.px.len() < WIDTH * HEIGHT / 2);
        self.wanted.clear();
        self.wanted
            .extend_from_slice(few.map_or(&[][..], |s| &s.px));
        self.every = few.is_none();
    }

    /// Calls `f(i)` for every pixel painted (by index, rows top to bottom) and stores the colour.
    pub fn paint_pixels(&mut self, mut f: impl FnMut(usize) -> Rgb) {
        if self.every {
            for (i, p) in self.px.iter_mut().enumerate() {
                *p = f(i);
            }
        } else {
            for &i in &self.wanted {
                self.px[i as usize] = f(i as usize);
            }
        }
    }

    /// Calls `f(x, y)` for every pixel painted and stores the colour it returns.
    pub fn paint(&mut self, mut f: impl FnMut(usize, usize) -> Rgb) {
        // one call of `f`, so it is inlined into the loop; locals, so the choice is made once
        let (every, wanted, px) = (self.every, &self.wanted[..], &mut self.px[..]);
        let n = if every { px.len() } else { wanted.len() };
        for k in 0..n {
            let i = if every { k } else { wanted[k] as usize };
            px[i] = f(i % WIDTH, i / WIDTH);
        }
    }

    /// Paints a picture that changes only from left to right: one row, copied down.
    pub fn paint_columns(&mut self, mut f: impl FnMut(usize) -> Rgb) {
        if !self.every {
            return self.paint_pixels(|i| f(i % WIDTH));
        }
        let (first, rest) = self.px.split_at_mut(WIDTH);
        for (x, p) in first.iter_mut().enumerate() {
            *p = f(x);
        }
        for row in rest.chunks_exact_mut(WIDTH) {
            row.copy_from_slice(first);
        }
    }
}

/// The canvas covers 640 x 400 mm: two millimetres per pixel.
pub const MM_PER_PX: f32 = 2.0;

/// How a component's LEDs sit around its centre before rotation and scale.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Shape {
    /// A circle 100 mm across (the LED ring of a 120 mm fan or a pump cap), LED 0 at the top,
    /// going clockwise.
    Ring,
    /// A straight line, 60 LEDs per metre, LED 0 on the left.
    Line,
}

impl Shape {
    /// Position in mm of LED `i` of `n` around the centre, before scale and rotation.
    pub fn local(self, i: usize, n: usize) -> (f32, f32) {
        match self {
            Shape::Ring => {
                let a = std::f32::consts::TAU * i as f32 / n as f32;
                (50.0 * a.sin(), -50.0 * a.cos())
            }
            Shape::Line => ((i as f32 - (n as f32 - 1.0) / 2.0) * 1000.0 / 60.0, 0.0),
        }
    }
}

/// Canvas position, in pixels, of each of `n` LEDs of a `shape` centred at `(x, y)` mm, scaled
/// by `(sx, sy)` along its own width and height (a negative scale mirrors it), then turned
/// `rotation` degrees clockwise.
pub fn place(
    shape: Shape,
    n: usize,
    centre: (f32, f32),
    rotation: f32,
    scale: (f32, f32),
) -> impl Iterator<Item = (f32, f32)> {
    (0..n).map(move |i| to_canvas(shape.local(i, n), centre, rotation, scale))
}

/// Canvas position, in pixels, of a point `(lx, ly)` mm from the centre of a component placed as
/// in `place`.
pub fn to_canvas(
    (lx, ly): (f32, f32),
    (x, y): (f32, f32),
    rotation: f32,
    (sx, sy): (f32, f32),
) -> (f32, f32) {
    let (sin, cos) = rotation.to_radians().sin_cos();
    let (lx, ly) = (lx * sx, ly * sy);
    (
        (x + lx * cos - ly * sin) / MM_PER_PX,
        (y + lx * sin + ly * cos) / MM_PER_PX,
    )
}

/// Where LED `led` of motherboard header `header` (0 to 2) sits until it is placed: each header one
/// row of 32 slots across the full width, the rows evenly spaced.
pub fn default_point(header: usize, led: usize) -> (f32, f32) {
    (
        (led as f32 + 0.5) * WIDTH as f32 / 32.0,
        (2 * header + 1) as f32 * HEIGHT as f32 / 6.0,
    )
}

/// Where pixel (`x`, `y`) of the canvas reads an effect drawn over the whole canvas and shown
/// squeezed into `area` (x, y, width, height in pixels): the index of that effect pixel; none
/// outside the area.
pub fn squeeze(area: [f32; 4], x: usize, y: usize) -> Option<usize> {
    let [ax, ay, aw, ah] = area;
    let (u, v) = ((x as f32 + 0.5 - ax) / aw, (y as f32 + 0.5 - ay) / ah);
    ((0.0..1.0).contains(&u) && (0.0..1.0).contains(&v))
        .then(|| (v * HEIGHT as f32) as usize * WIDTH + (u * WIDTH as f32) as usize)
}

/// The canvas pixels each LED reads: the nearest pixel, or every pixel of the round patch its
/// size covers, averaged.
pub struct Samples {
    px: Box<[u32]>,
    /// LED `k` reads `px[ends[k - 1]..ends[k]]` (from 0 for the first).
    ends: Box<[u32]>,
}

impl Samples {
    /// `points` are LED positions in canvas pixels; positions off the canvas take its edge.
    pub fn new(points: impl IntoIterator<Item = (f32, f32)>) -> Self {
        Self::sized(points.into_iter().map(|(x, y)| (x, y, 0.0)))
    }

    /// Like `new`, each LED with the radius in pixels of the patch it averages (under 1: the
    /// nearest pixel alone). A patch keeps the part on the canvas.
    pub fn sized(points: impl IntoIterator<Item = (f32, f32, f32)>) -> Self {
        let at = |v: f32, n: usize| (v.round().max(0.0) as usize).min(n - 1);
        let (mut px, mut ends) = (Vec::new(), Vec::new());
        for (x, y, r) in points {
            let r = r.min(MAX_RADIUS);
            let before = px.len();
            if r >= 1.0 {
                let (x0, x1) = (
                    (x - r).ceil().max(0.0) as usize,
                    ((x + r).floor() as usize).min(WIDTH - 1),
                );
                let (y0, y1) = (
                    (y - r).ceil().max(0.0) as usize,
                    ((y + r).floor() as usize).min(HEIGHT - 1),
                );
                for py in y0..=y1 {
                    for qx in x0..=x1 {
                        if (qx as f32 - x).powi(2) + (py as f32 - y).powi(2) <= r * r {
                            px.push((py * WIDTH + qx) as u32);
                        }
                    }
                }
            }
            if px.len() == before {
                px.push((at(y, HEIGHT) * WIDTH + at(x, WIDTH)) as u32); // small, or wholly off the canvas
            }
            ends.push(px.len() as u32);
        }
        Self {
            px: px.into(),
            ends: ends.into(),
        }
    }

    /// Table for `per_header` LEDs on each of the three motherboard headers, in header order: the
    /// point `layout` gives an LED (from the layout editor), else its place in the default row,
    /// with the radius `sizes` gives it (none: one pixel).
    pub fn headers(layout: &[Vec<[f32; 2]>], sizes: &[Vec<f32>], per_header: usize) -> Self {
        Self::sized((0..3).flat_map(|h| {
            (0..per_header).map(move |i| {
                let (x, y) = layout
                    .get(h)
                    .and_then(|l| l.get(i))
                    .map_or(default_point(h, i), |&[x, y]| (x, y));
                (
                    x,
                    y,
                    sizes.get(h).and_then(|s| s.get(i)).copied().unwrap_or(0.0),
                )
            })
        }))
    }

    pub fn len(&self) -> usize {
        self.ends.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// Like `sample`, for an effect drawn over the whole canvas and shown squeezed into `area`
    /// (`squeeze`): calls `each` with an LED's number and its average over the patch pixels inside
    /// the area; LEDs whose patch lies wholly outside it are skipped.
    pub fn sample_in(&self, canvas: &Canvas, area: [f32; 4], mut each: impl FnMut(usize, Rgb)) {
        let mut from = 0;
        for (k, &end) in self.ends.iter().enumerate() {
            let patch = &self.px[from..end as usize];
            from = end as usize;
            let (mut sum, mut n) = ([0u32; 3], 0u32);
            for &i in patch {
                if let Some(j) = squeeze(area, i as usize % WIDTH, i as usize / WIDTH) {
                    for (s, &c) in sum.iter_mut().zip(&canvas.px[j]) {
                        *s += u32::from(c);
                    }
                    n += 1;
                }
            }
            if n > 0 {
                each(k, sum.map(|s| ((s + n / 2) / n) as u8));
            }
        }
    }

    /// Fills `out` with the canvas colour under each LED, averaged over its patch (as many as
    /// both hold).
    pub fn sample(&self, canvas: &Canvas, out: &mut [Rgb]) {
        let mut from = 0;
        for (o, &end) in out.iter_mut().zip(self.ends.iter()) {
            let patch = &self.px[from..end as usize];
            from = end as usize;
            if let [one] = patch {
                *o = canvas.px[*one as usize];
                continue;
            }
            let mut sum = [0u32; 3];
            for &i in patch {
                for (s, &c) in sum.iter_mut().zip(&canvas.px[i as usize]) {
                    *s += u32::from(c);
                }
            }
            let n = patch.len() as u32;
            *o = sum.map(|s| ((s + n / 2) / n) as u8);
        }
    }
}

/// The largest patch an LED averages: 20 pixels round (40 mm).
pub const MAX_RADIUS: f32 = 20.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_by_columns_is_the_same_on_every_row() {
        let (mut a, mut b) = (Canvas::default(), Canvas::default());
        a.paint(|x, _| [x as u8, 7, 0]);
        b.paint_columns(|x| [x as u8, 7, 0]);
        assert!(a.px == b.px);
    }

    #[test]
    fn samples_the_pixel_under_each_led() {
        let mut c = Canvas::default();
        c.paint(|x, y| [x as u8, y as u8, 0]);
        let s = Samples::new([(0.0, 0.0), (10.4, 20.6), (-5.0, 999.0)]);
        let mut out = [[9; 3]; 3];
        s.sample(&c, &mut out);
        assert_eq!(out, [[0, 0, 0], [10, 21, 0], [0, (HEIGHT - 1) as u8, 0]]);
    }

    #[test]
    fn a_large_led_averages_the_patch_it_covers() {
        let mut c = Canvas::default();
        c.paint(|x, _| if x < 100 { [200, 0, 0] } else { [0, 0, 200] }); // red left of x 100, blue right
        let s = Samples::sized([
            (100.0, 50.0, 0.0),
            (99.5, 50.0, 4.0),
            (300.0, 100.0, 4.0),
            (-50.0, -50.0, 4.0),
        ]);
        let mut out = [[0; 3]; 4];
        s.sample(&c, &mut out);
        assert_eq!(out[0], [0, 0, 200], "one pixel: the nearest");
        assert!(
            out[1][0] > 60 && out[1][2] > 60,
            "astride the edge: some of each, {:?}",
            out[1]
        );
        assert_eq!(out[2], [0, 0, 200], "all blue under it");
        assert_eq!(out[3], [200, 0, 0], "off the canvas: its edge pixel");
        // painting only what is sampled gives the same colours
        let mut only = Canvas::default();
        only.paint_only(Some(&s));
        only.paint(|x, _| if x < 100 { [200, 0, 0] } else { [0, 0, 200] });
        let mut again = [[0; 3]; 4];
        s.sample(&only, &mut again);
        assert_eq!(out, again);
    }

    #[test]
    fn shapes_turn_and_scale_around_their_centre() {
        let near =
            |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
        let ring: Vec<_> = place(Shape::Ring, 4, (100.0, 100.0), 0.0, (1.0, 1.0)).collect();
        // top, right, bottom, left of a 100 mm circle around (50, 50) px
        for (got, want) in ring
            .iter()
            .zip([(50.0, 25.0), (75.0, 50.0), (50.0, 75.0), (25.0, 50.0)])
        {
            assert!(near(*got, want), "{got:?} != {want:?}");
        }
        // stretched to an oval twice as wide and mirrored: LED 1 now on the left
        let oval: Vec<_> = place(Shape::Ring, 4, (100.0, 100.0), 0.0, (-2.0, 1.0)).collect();
        assert!(
            near(oval[1], (0.0, 50.0)) && near(oval[0], (50.0, 25.0)),
            "{oval:?}"
        );
        let line: Vec<_> = place(Shape::Line, 3, (0.0, 0.0), 90.0, (2.0, 2.0)).collect();
        // three LEDs 1000/60 mm apart, doubled, standing upright after a quarter turn
        let step = 2.0 * 1000.0 / 60.0 / MM_PER_PX;
        for (got, want) in line.iter().zip([(0.0, -step), (0.0, 0.0), (0.0, step)]) {
            assert!(near(*got, want), "{got:?} != {want:?}");
        }
    }

    #[test]
    fn an_effect_squeezed_into_an_area_reads_its_whole_width_there() {
        let mut c = Canvas::default();
        c.paint(|x, _| [(x / 2) as u8, 0, 0]);
        let s = Samples::new([(80.0, 100.0), (240.0, 100.0)]);
        let mut got = Vec::new();
        s.sample_in(&c, [0.0, 0.0, 160.0, 200.0], |k, rgb| got.push((k, rgb)));
        assert_eq!(
            got.len(),
            1,
            "the LED right of the area is left out: {got:?}"
        );
        assert_eq!(got[0].0, 0);
        assert!(
            (79..=81).contains(&got[0].1[0]),
            "the middle of the area reads the middle of the effect: {got:?}"
        );
        assert_eq!(squeeze([10.0, 10.0, 20.0, 20.0], 9, 15), None);
        assert_eq!(
            squeeze([10.0, 10.0, 20.0, 20.0], 10, 10),
            Some(5 * WIDTH + 8),
            "its corner pixel reads the effect by pixel centres, near its corner"
        );
        assert_eq!(
            squeeze([0.0, 0.0, 0.0, 0.0], 0, 0),
            None,
            "an empty area covers nothing"
        );
    }
}
