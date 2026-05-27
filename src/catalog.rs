//! 壁纸元数据获取：WinHTTP 传输 + 日缓存 + 市场重试。

pub mod cache;
pub mod http;
pub mod source;

pub use http::HttpClient;
pub use source::BingCatalog;
