use bing_wallpaper_changer::config::{
    build_market_url, default_markets, normalize_base_url, AppConfig,
};

#[test]
fn parse_partial_json_uses_defaults_for_missing_sections() {
    let json = r#"{
  "api": {
    "markets": ["CN/zh", "US/en"]
  }
}"#;
    let mut cfg: AppConfig = serde_json::from_str(json).expect("parse");
    cfg.normalize();
    assert_eq!(cfg.api.markets, vec!["CN/zh", "US/en"]);
    assert_eq!(cfg.api.markets.len(), 2);
    assert_eq!(cfg.image.min_width, 1027);
    assert_eq!(cfg.wallpaper.style, "fill");
    assert_eq!(cfg.location.timezone_hours, 8);
}

#[test]
fn empty_markets_falls_back_to_all_thirteen() {
    let json = r#"{
  "api": {
    "markets": []
  }
}"#;
    let mut cfg: AppConfig = serde_json::from_str(json).expect("parse");
    cfg.normalize();
    assert_eq!(cfg.api.markets.len(), 13);
    assert_eq!(cfg.api.markets, default_markets());
}

#[test]
fn markets_deduplicated() {
    let json = r#"{
  "api": {
    "markets": ["CN/zh", "CN/zh", "US/en"]
  }
}"#;
    let mut cfg: AppConfig = serde_json::from_str(json).expect("parse");
    cfg.normalize();
    assert_eq!(cfg.api.markets, vec!["CN/zh", "US/en"]);
}

#[test]
fn custom_api_base_url() {
    let url = build_market_url("https://example.com/", "JP/ja");
    assert_eq!(url, "https://example.com/JP/ja.json");
    assert_eq!(normalize_base_url("https://a.com/"), "https://a.com");
}
