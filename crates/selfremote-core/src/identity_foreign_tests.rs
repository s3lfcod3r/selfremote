use super::*;

fn wan(coord: &str, relay: &str, token: &str) -> WanConfig {
    WanConfig {
        coord_url: coord.into(),
        relay_url: relay.into(),
        relay_auth_token: token.into(),
        enable_public_fallback: true,
        ..WanConfig::default()
    }
}

#[test]
fn old_profile_loses_foreign_servers_and_their_token() {
    let mut cfg = wan(
        "https://openuu.1kb.ren",
        "https://openuu-relay.1kb.ren",
        "old-token",
    );
    assert!(cfg.remove_foreign_servers());
    assert_eq!(cfg, WanConfig::default());
    assert!(!cfg.remove_foreign_servers());
}

#[test]
fn own_servers_survive_but_public_fallback_never_does() {
    let mut cfg = wan("https://coord.example.net", "https://relay.example.net", "mine");
    assert!(cfg.remove_foreign_servers());
    assert_eq!(cfg.coord_url, "https://coord.example.net");
    assert_eq!(cfg.relay_url, "https://relay.example.net");
    assert_eq!(cfg.relay_auth_token, "mine");
    assert!(!cfg.enable_public_fallback);
}

#[test]
fn defaults_name_own_servers_only() {
    let cfg = WanConfig::default();
    assert!(cfg.relay_auth_token.is_empty());
    assert!(!crate::foreign::is_foreign_url(&cfg.relay_url));
    assert!(!crate::foreign::is_foreign_url(&cfg.coord_url));
}
