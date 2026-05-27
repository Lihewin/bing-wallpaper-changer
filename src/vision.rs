//! 内存图像处理：WIC JPEG 解码与壁纸模式评分。

pub mod decode;
pub mod scorer;

pub use decode::{decode_jpeg, init_com, RgbImage};
pub use scorer::{score_image, ScoreResult};
