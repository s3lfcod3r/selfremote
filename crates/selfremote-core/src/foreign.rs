//! SelfRemote: servers this build must never contact. Old profiles and tickets
//! created by the original app can still name them.

const FOREIGN_SUFFIXES: &[&str] = &["1kb.ren", "iroh.link", "iroh.network", "n0.computer"];

pub fn is_foreign_host(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    FOREIGN_SUFFIXES.iter().any(|s| {
        host == *s
            || host
                .strip_suffix(s)
                .is_some_and(|rest| rest.ends_with('.'))
    })
}

pub fn is_foreign_url(raw: &str) -> bool {
    reqwest::Url::parse(raw.trim())
        .ok()
        .and_then(|u| u.host_str().map(is_foreign_host))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_foreign_servers_only() {
        for url in [
            "https://openuu.1kb.ren",
            "https://OPENUU-relay.1kb.ren./relay",
            "https://euw1-1.relay.n0.iroh.link./",
            "https://dns.iroh.link/pkarr",
        ] {
            assert!(is_foreign_url(url), "{url}");
        }
        for url in [
            "https://selfremote-coord.s3lfcod3r.workers.dev",
            "https://not1kb.ren",
            "https://1kb.ren.example.net",
            "http://127.0.0.1:1",
            "",
        ] {
            assert!(!is_foreign_url(url), "{url}");
        }
    }
}
