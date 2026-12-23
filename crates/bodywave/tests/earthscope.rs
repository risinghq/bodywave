use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bodywave::event::Config;
use bodywave::fetch::earthscope::{Tokens, serves};
use bodywave::fetch::stationxml;
use bodywave::net::{self, Error, login};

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

#[test]
fn the_login_is_stored_apart_from_the_earthscope_cli() {
    let folder = login::folder().unwrap();
    assert!(folder.ends_with(".earthscope/bodywave"), "{folder:?}");
}

#[test]
fn one_caller_at_a_time_renews_a_stored_login() {
    let folder = tempfile::tempdir().unwrap();
    let tokens = folder.path().join("tokens.json");
    let expired = serde_json::to_string(&Tokens {
        access_token: Some(jwt(1)),
        refresh_token: Some("r1".into()),
        ..Tokens::default()
    })
    .unwrap();
    fs::write(&tokens, &expired).unwrap();

    let renewed = jwt(u64::MAX / 2);
    let renewals = AtomicUsize::new(0);
    let together = Barrier::new(2);
    let renew = |stored: &Tokens| {
        renewals.fetch_add(1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(200));
        Ok(Tokens {
            access_token: Some(renewed.clone()),
            refresh_token: Some("r2".into()),
            ..stored.clone()
        })
    };
    let caller = || {
        together.wait();
        login::access_token(folder.path(), renew).unwrap()
    };
    thread::scope(|scope| {
        let callers = [scope.spawn(caller), scope.spawn(caller)];
        for caller in callers {
            assert_eq!(caller.join().unwrap(), Some(renewed.clone()));
        }
    });
    assert_eq!(renewals.load(Ordering::SeqCst), 1);
    let saved = fs::read_to_string(&tokens).unwrap();
    assert!(saved.contains("\"r2\""), "{saved}");

    for (failure, kept) in [
        (Error::Failed("no network".into()), true),
        (Error::Login("refused".into()), false),
    ] {
        fs::write(&tokens, &expired).unwrap();
        login::access_token(folder.path(), |_| Err(failure)).unwrap_err();
        assert_eq!(tokens.exists(), kept);
    }
}

#[test]
fn records_send_the_token_to_no_other_host() {
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/yauca-2013");
    let read = |file| fs::read_to_string(format!("{fixture}/{file}")).unwrap();
    let mut config = Config::parse(&read("event.toml")).unwrap();
    let channels = stationxml::parse(&read("stations.xml")).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    config.stations.service = format!("http://{}", listener.local_addr().unwrap());

    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut request = BufReader::new(stream);
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            assert_ne!(request.read_line(&mut head).unwrap(), 0);
        }
        head.make_ascii_lowercase();
        let length = head
            .lines()
            .find_map(|line| line.strip_prefix("content-length:"))
            .map_or(0, |n| n.trim().parse().unwrap());
        request.read_exact(&mut vec![0; length]).unwrap();
        request
            .get_mut()
            .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
            .unwrap();
        head
    });
    net::records(&config, &channels, Some("secret")).unwrap();
    let head = server.join().unwrap();
    assert!(!head.contains("authorization"), "{head}");
}
