//! Decides whether a saved login belongs to the page asking for it. This is
//! the anti-phishing boundary, so it errs towards "no".

use url::{Host, Url};

fn parse(raw: &str) -> Option<Url> {
    let raw = raw.trim();
    if raw.contains("://") {
        Url::parse(raw).ok()
    } else {
        Url::parse(&format!("https://{raw}")).ok()
    }
}

fn without_www(host: &str) -> &str {
    host.strip_prefix("www.").unwrap_or(host)
}

/// True if a login saved for `saved` may be filled into `page`.
pub fn matches(saved: &str, page: &str) -> bool {
    let (Some(saved), Some(page)) = (parse(saved), Url::parse(page).ok()) else {
        return false;
    };
    let (Some(saved_host), Some(page_host)) = (saved.host(), page.host()) else {
        return false;
    };

    let local = matches!(&page_host, Host::Domain("localhost"))
        || matches!(&page_host, Host::Ipv4(ip) if ip.is_loopback())
        || matches!(&page_host, Host::Ipv6(ip) if ip.is_loopback());
    // Plain http only where the login was explicitly saved for it.
    let scheme_ok = match page.scheme() {
        "https" => true,
        "http" => saved.scheme() == "http" || local,
        _ => false,
    };
    if !scheme_ok {
        return false;
    }
    // A port written on the saved login must match.
    if saved.port().is_some() && saved.port() != page.port() {
        return false;
    }

    match (saved_host, page_host) {
        (Host::Domain(saved), Host::Domain(page)) => {
            let (saved, page) = (without_www(saved), without_www(page));
            saved == page
                // Subdomains, but never below a public suffix such as
                // `co.uk` or `github.io`, whose subdomains are strangers.
                || (psl::domain_str(saved).is_some()
                    && page.strip_suffix(saved).is_some_and(|p| p.ends_with('.')))
        }
        (saved, page) => saved == page,
    }
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn same_site_and_subdomains() {
        assert!(matches("https://github.com", "https://github.com/login"));
        assert!(matches("github.com", "https://www.github.com/"));
        assert!(matches("https://example.com", "https://login.example.com/"));
        assert!(matches("http://192.168.1.1", "http://192.168.1.1/admin"));
        assert!(matches("localhost:3000", "http://localhost:3000/"));
    }

    #[test]
    fn rejects_lookalikes_and_wider_scopes() {
        for (saved, page) in [
            ("github.com", "https://github.com.evil.io/"),
            ("github.com", "https://evilgithub.com/"),
            ("github.com", "https://evil.io/github.com"),
            ("github.com", "https://github.com@evil.io/"),
            ("login.example.com", "https://example.com/"),
            ("github.io", "https://someone.github.io/"),
            ("co.uk", "https://bank.co.uk/"),
            ("192.168.1.1", "https://10.192.168.1.1/"),
            ("github.com", "http://github.com/"),
            ("https://example.com:8443", "https://example.com/"),
            ("github.com", "file:///github.com"),
            ("", "https://github.com/"),
        ] {
            assert!(!matches(saved, page), "{saved} must not match {page}");
        }
    }
}
