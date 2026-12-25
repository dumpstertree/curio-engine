use crate::build::cards::shape;
use crate::build::layer_paint::{CARD_HUES, CARD_SHADES, HUES, LayerPaint, SHADES};
use crate::build::look::Look;
use crate::build::mean::Mean;
use crate::ground::soil::Soil;
use crate::{Colour, CoverFile, CoverOptions, ElementType, MADE_PICTURES, PartFile, Picture, Setting};

const ROWS: u32 = 16;
const CARD: u32 = 32;
const WIDTH: u32 = 256;
const LARGEST: u32 = 64;

/// The one picture a whole cover is coloured from, so every tile is drawn with one material.
#[derive(Debug, Clone, Default)]
pub struct Paints {
    pub picture: Picture,
    pub layers: Vec<LayerPaint>,
    // the row being filled: x, y and height
    shelf: (u32, u32, u32),
}

impl Paints {
    pub fn new(file: &CoverFile, options: &CoverOptions, soil: Option<&Soil>) -> Paints {
        let mut out = Paints { picture: Picture::new(WIDTH, 16), ..Default::default() };
        for layer in &file.layers {
            // only where its foot shows it
            let soil = soil.filter(|_| layer.number("ground_blend") > 0.0);
            let few: Vec<Option<Colour>> = soil.map_or(vec![None], |x| x.few.iter().copied().map(Some).collect());
            let all: Vec<Option<Colour>> = soil.map_or(vec![None], |x| x.colours.iter().copied().map(Some).collect());
            let paint = match layer.element().filter(|_| layer.on) {
                None => LayerPaint::default(),
                Some(ElementType::Card) => out.cards(file, layer, options, &few),
                Some(ElementType::Model) => out.models(file, layer, options),
                Some(_) => out.bands(file, layer, options, &all),
            };
            out.layers.push(paint);
        }
        // whole powers of two, and no uv is final before the height is
        let height = out.picture.height.next_power_of_two();
        out.picture.grow_to(height);
        let size = [WIDTH as f32, height as f32];
        for layer in &mut out.layers {
            for band in &mut layer.bands {
                *band = band.map(|p| [p[0] / size[0], p[1] / size[1]]);
            }
            for cell in layer.cells.iter_mut().flatten() {
                *cell = [cell[0] / size[0], cell[1] / size[1], cell[2] / size[0], cell[3] / size[1]];
            }
        }
        out
    }

    // a free place `w` by `h`
    fn room(&mut self, w: u32, h: u32) -> (u32, u32) {
        let (mut x, mut y, mut row) = self.shelf;
        if x + w > WIDTH {
            (x, y, row) = (0, y + row, 0);
        }
        self.shelf = (x + w, y, row.max(h));
        self.picture.grow_to(y + h);
        (x, y)
    }

    // the uvs, in pixels, of a cell painted with a border that repeats its edge, so filtering brings in no neighbour
    fn cell(&mut self, w: u32, h: u32, colour: impl Fn(f32, f32) -> (Colour, bool)) -> [f32; 4] {
        let (x, y) = self.room(w + 2, h + 2);
        for j in 0..h + 2 {
            for i in 0..w + 2 {
                let at = |k: u32, n: u32| (k.clamp(1, n) as f32 - 0.5) / n as f32;
                let (colour, there) = colour(at(i, w), at(j, h));
                let [r, g, b] = colour.bytes();
                self.picture
                    .set(x + i, y + j, [r, g, b, if there { 255 } else { 0 }]);
            }
        }
        [x as f32 + 1.0, y as f32 + 1.0, (x + 1 + w) as f32, (y + 1 + h) as f32]
    }

    fn bands(&mut self, file: &CoverFile, layer: &PartFile, options: &CoverOptions, grounds: &[Option<Colour>]) -> LayerPaint {
        let looks: Vec<Look> = grounds
            .iter()
            .map(|x| Look::new(file, layer, options, *x))
            .collect();
        // a strand is wider at its root, so there is more of that end; a chip is as wide all along
        let taper = if layer.element() == Some(ElementType::Strand) { layer.number("taper") } else { 0.0 };
        let mut out = LayerPaint { grounds: grounds.len(), ..Default::default() };
        let mut means: Vec<Mean> = (0..HUES).map(|_| Mean::default()).collect();
        for (look, shade) in looks.iter().flat_map(|x| (0..SHADES).map(move |s| (x, s))) {
            let (x, y) = self.room(HUES as u32 + 2, ROWS);
            for i in 0..HUES as u32 + 2 {
                let column = i.clamp(1, HUES as u32) - 1;
                for row in 0..ROWS {
                    let t = row as f32 / (ROWS - 1) as f32;
                    let colour = look.at(column as f32 / (HUES - 1) as f32, shade as f32 / (SHADES - 1) as f32, t);
                    let [r, g, b] = colour.bytes();
                    self.picture.set(x + i, y + row, [r, g, b, 255]);
                    if (1..=HUES as u32).contains(&i) {
                        means[column as usize].add(colour, 1.0 - taper * t);
                    }
                }
            }
            out.bands.extend((0..HUES).map(|i| {
                let u = x as f32 + i as f32 + 1.5;
                [[u, y as f32 + 0.5], [u, (y + ROWS) as f32 - 0.5]]
            }));
        }
        out.mean = means.iter().map(Mean::get).collect();
        out
    }

    fn cards(&mut self, file: &CoverFile, layer: &PartFile, options: &CoverOptions, grounds: &[Option<Colour>]) -> LayerPaint {
        let looks: Vec<Look> = grounds
            .iter()
            .map(|x| Look::new(file, layer, options, *x))
            .collect();
        let name = layer.text("picture");
        let own = options
            .pictures
            .iter()
            .find(|x| x.0 == name && x.1.width > 0 && x.1.height > 0)
            .map(|x| &x.1);
        let lobes = layer.number("lobes") as usize;
        let mut out = LayerPaint { grounds: grounds.len(), ..Default::default() };
        let mut means: Vec<Mean> = (0..CARD_HUES).map(|_| Mean::default()).collect();
        for (look, shade) in looks
            .iter()
            .flat_map(|x| (0..CARD_SHADES).map(move |s| (x, s)))
        {
            let mut cells = vec![];
            for (hue, mean) in means.iter_mut().enumerate() {
                let shade = shade as f32 / (CARD_SHADES - 1) as f32;
                let hue = hue as f32 / (CARD_HUES - 1) as f32;
                let at = |u: f32, v: f32| match own {
                    Some(picture) => {
                        let [r, g, b, a] = picture.sample([u, v]);
                        let colour = Colour::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
                        (look.finish(colour, shade, 1.0 - v), a >= 128)
                    }
                    // outside it the colour goes on, so nothing dark is filtered in at its edge
                    None => match shape(&name, lobes, u * 2.0 - 1.0, 1.0 - v) {
                        Some(t) => (look.at(hue, shade, t), true),
                        None => (look.at(hue, shade, 0.7), false),
                    },
                };
                let (w, h) = own.map_or((CARD, CARD), |x| (x.width.min(LARGEST), x.height.min(LARGEST)));
                for j in 0..h {
                    for i in 0..w {
                        if let (colour, true) = at((i as f32 + 0.5) / w as f32, (j as f32 + 0.5) / h as f32) {
                            mean.add(colour, 1.0);
                        }
                    }
                }
                cells.push(self.cell(w, h, at));
            }
            out.cells.push(cells);
        }
        out.mean = (0..HUES)
            .map(|i| means[i * (CARD_HUES - 1) / (HUES - 1)].get())
            .collect();
        out
    }

    // the artist's own colours, tinted
    fn models(&mut self, file: &CoverFile, layer: &PartFile, options: &CoverOptions) -> LayerPaint {
        let look = Look {
            under_dark: 0.0,
            glow: 0.0,
            ground: None,
            ..Look::new(file, layer, options, None)
        };
        let mut out = LayerPaint::default();
        let mut mean = Mean::default();
        let Setting::Weights(list) = layer.get("models") else { return out };
        for (name, weight) in list.iter().filter(|x| x.1 > 0.0) {
            let Some((_, model)) = options
                .models
                .iter()
                .find(|x| x.0 == *name && !x.1.is_empty())
            else {
                continue;
            };
            let cells = model
                .pictures
                .iter()
                .map(|picture| {
                    let (w, h) = (picture.width.clamp(1, LARGEST), picture.height.clamp(1, LARGEST));
                    let at = |u: f32, v: f32| {
                        let [r, g, b, _] = picture.sample([u, v]);
                        (look.finish(Colour::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0), 0.5, 1.0), true)
                    };
                    for j in 0..8 {
                        for i in 0..8 {
                            mean.add(at((i as f32 + 0.5) / 8.0, (j as f32 + 0.5) / 8.0).0, *weight);
                        }
                    }
                    self.cell(w, h, at)
                })
                .collect();
            out.cells.push(cells);
        }
        out.mean = vec![mean.get(); HUES];
        out
    }
}

/// Whether `name` is a picture the cover makes itself.
pub fn is_made(name: &str) -> bool {
    MADE_PICTURES.contains(&name)
}
