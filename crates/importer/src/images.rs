//! 位图 → 有损 WebP。

use crate::{Bitmap, Error, Result};

impl Bitmap {
    /// `quality` 0–100。
    pub fn to_webp(&self, quality: f32) -> Result<Vec<u8>> {
        let mut config = webp::WebPConfig::new().map_err(|()| Error::WebP("初始化失败".into()))?;
        config.quality = quality;
        config.method = 2; // 默认 4 更慢，体积只略小
        webp::Encoder::from_rgba(&self.rgba, self.width, self.height)
            .encode_advanced(&config)
            .map(|data| data.to_vec())
            .map_err(|e| Error::WebP(format!("{e:?}")))
    }
}
