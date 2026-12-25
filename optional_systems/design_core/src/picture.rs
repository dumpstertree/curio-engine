/// An RGBA picture, 8 bits a channel, sRGB, top row first.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Picture {
    pub fn new(width: u32, height: u32) -> Picture {
        Picture {
            width,
            height,
            rgba: vec![0; (width * height * 4) as usize],
        }
    }

    pub fn get(&self, x: u32, y: u32) -> [u8; 4] {
        if x >= self.width || y >= self.height {
            return [0; 4];
        }
        let i = ((y * self.width + x) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }

    pub fn set(&mut self, x: u32, y: u32, colour: [u8; 4]) {
        if x < self.width && y < self.height {
            let i = ((y * self.width + x) * 4) as usize;
            self.rgba[i..i + 4].copy_from_slice(&colour);
        }
    }

    /// The pixel nearest `uv`, 0 to 1 across each side.
    pub fn sample(&self, uv: [f32; 2]) -> [u8; 4] {
        if self.width == 0 || self.height == 0 {
            return [255; 4];
        }
        let x = (uv[0].clamp(0.0, 1.0) * self.width as f32) as u32;
        let y = (uv[1].clamp(0.0, 1.0) * self.height as f32) as u32;
        self.get(x.min(self.width - 1), y.min(self.height - 1))
    }

    /// Taller, keeping what is drawn.
    pub fn grow_to(&mut self, height: u32) {
        if height > self.height {
            self.rgba.resize((self.width * height * 4) as usize, 0);
            self.height = height;
        }
    }
}
