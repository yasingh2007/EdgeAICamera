pub struct MotionEstimator {
    prev: Option<Vec<u8>>,
    ema: f32,
}

impl MotionEstimator {
    pub fn new() -> Self {
        Self { prev: None, ema: 0.0 }
    }

    pub fn score(&mut self, rgb: &[u8]) -> f32 {
        let Some(prev) = &self.prev else {
            self.prev = Some(rgb.to_vec());
            return 0.0;
        };
        if prev.len() != rgb.len() {
            self.prev = Some(rgb.to_vec());
            return 0.0;
        }
        let mut diff = 0u64;
        for (a, b) in prev.iter().zip(rgb.iter()) {
            diff += a.abs_diff(*b) as u64;
        }
        let mean = diff as f32 / (rgb.len() as f32);
        self.ema = self.ema * 0.95 + mean * 0.05;
        self.prev = Some(rgb.to_vec());
        mean
    }

    pub fn baseline(&self) -> f32 {
        self.ema.max(1.0)
    }
}

impl Default for MotionEstimator {
    fn default() -> Self {
        Self::new()
    }
}
