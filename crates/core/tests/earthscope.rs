//! The EarthScope login: which hosts get the token, when it is renewed, and
//! what a renewal keeps.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bodywave_core::fetch::earthscope::{Tokens, serves};

fn jwt(exp: u64) -> String {
    let payload = URL_SAFE_NO_PAD.encode(format!(r#"{{"exp":{exp},"aud":"x"}}"#));
    format!("eyJhbGciOiJSUzI1NiJ9.{payload}.c2ln")
}

#[test]
fn only_earthscope_hosts_get_the_token() {
    for (url, expected) in [
        (
            "https://service.earthscope.org/fdsnws/dataselect/1/query",
            true,
        ),
        ("https://earthscope.org", true),
        ("https://SERVICE.EarthScope.org:443/x", true),
        ("https://geofon.gfz.de/fdsnws/dataselect/1/query", false),
        ("https://earthscope.org.evil.example/fdsnws", false),
        ("https://notearthscope.org/fdsnws", false),
        ("https://evil.example/?earthscope.org", false),
        ("https://earthscope.org@evil.example/", false),
        ("ftp://service.earthscope.org", false),
    ] {
        assert_eq!(serves(url), expected, "{url}");
    }
}

#[test]
fn an_access_token_is_used_until_five_minutes_before_expiry() {
    let now = 1_800_000_000;
    for (exp, fresh) in [
        (now + 3600, true),
        (now + 301, true),
        (now + 300, false),
        (now - 10, false),
    ] {
        let tokens = Tokens {
            access_token: Some(jwt(exp)),
            ..Tokens::default()
        };
        assert_eq!(tokens.fresh(now).is_some(), fresh, "exp {exp}, now {now}");
    }
    let opaque = Tokens {
        access_token: Some("not-a-jwt".into()),
        ..Tokens::default()
    };
    assert_eq!(opaque.fresh(now), None);
}

#[test]
fn a_renewal_keeps_the_refresh_token_unless_rotated() {
    let stored = Tokens {
        access_token: Some(jwt(1)),
        id_token: Some("id".into()),
        refresh_token: Some("r1".into()),
    };
    let kept = stored
        .refreshed(r#"{"access_token":"a2","expires_in":86400}"#)
        .unwrap();
    assert_eq!(kept.access_token.as_deref(), Some("a2"));
    assert_eq!(kept.refresh_token.as_deref(), Some("r1"));
    assert_eq!(kept.id_token.as_deref(), Some("id"));

    let rotated = stored
        .refreshed(r#"{"access_token":"a2","refresh_token":"r2"}"#)
        .unwrap();
    assert_eq!(rotated.refresh_token.as_deref(), Some("r2"));

    assert!(stored.refreshed(r#"{"error":"invalid_grant"}"#).is_err());
}
