/// The pictures on a garment that was made elsewhere, seen by its texture
/// coordinates. Both have four bytes for each pixel, top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    /// Width and height (pixels), a power of two.
    pub side: u32,
    /// Color (sRGB) and roughness.
    pub color: Vec<u8>,
    /// Slope of the surface (x and y of its normal), metal, and nothing.
    pub relief: Vec<u8>,
}

impl Sheet {
    /// Of one color, for tests.
    pub fn plain([r, g, b]: [u8; 3]) -> Self {
        Self {
            side: 4,
            color: [r, g, b, 200].repeat(16),
            relief: [128, 128, 0, 255].repeat(16),
        }
    }

    /// The same pictures with sides of another length, also a power of two.
    pub fn sized(&self, side: u32) -> Self {
        let resize = |pixels: &[u8]| {
            let (from, to) = (self.side as usize, side as usize);
            let mut result = Vec::with_capacity(to * to * 4);
            let shrink = (from / to).max(1);
            for y in 0..to {
                for x in 0..to {
                    let (left, top) = (x * from / to, y * from / to);
                    for channel in 0..4 {
                        let mut sum = 0;
                        for k in 0..shrink * shrink {
                            let (x, y) = (left + k % shrink, top + k / shrink);
                            sum += usize::from(pixels[(y * from + x) * 4 + channel]);
                        }
                        result.push((sum / (shrink * shrink)) as u8);
                    }
                }
            }
            result
        };
        Self {
            side,
            color: resize(&self.color),
            relief: resize(&self.relief),
        }
    }
}
