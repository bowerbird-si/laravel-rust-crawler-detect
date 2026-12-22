//! Focused checks for crawler matching, state and limits.

use laravel_rust_crawler_detect_core::{
    CrawlerDetect, CrawlerDetectError, Detection, Limits, RAW_CRAWLERS, RAW_EXCLUSIONS, compile_regex,
};

#[test]
fn detector_is_send_and_sync() {
    fn assert_traits<T: Send + Sync>() {}
    assert_traits::<CrawlerDetect>();
    assert_traits::<Detection>();
}

#[test]
fn input_and_header_limits_enforced() -> Result<(), CrawlerDetectError> {
    let limits = Limits::default().with_max_headers(2).with_max_input_bytes(10);
    let mut detector = CrawlerDetect::with_limits(limits);
    assert_eq!(detector.limits(), &limits);
    assert!(detector.try_is_crawler(Some("Googlebot"))?);
    assert_eq!(
        detector.try_is_crawler(Some("Googlebot/1")),
        Err(CrawlerDetectError::InputTooLong { len: 11, max: 10 })
    );
    assert_eq!(detector.get_matches(), None);
    assert!(!detector.is_crawler(Some("Googlebot/1")));
    assert!(detector.try_is_crawler(Some("Googlebot/"))?);
    detector.try_set_http_headers([("User-Agent", "Googlebot")])?;
    assert_eq!(detector.try_set_user_agent(None)?, Some("Googlebot "));
    assert_eq!(
        detector.try_set_http_headers(std::iter::repeat(("Ignored", ""))),
        Err(CrawlerDetectError::TooManyHeaders { count: 3, max: 2 })
    );
    assert_eq!(detector.try_set_user_agent(None)?, Some("Googlebot "));
    assert_eq!(
        detector.detect_headers([("User-Agent", &["12345", "6789"][..])]),
        Err(CrawlerDetectError::InputTooLong { len: 11, max: 10 })
    );
    assert!(!detector.detect_headers([("Cookie", "12345678901")])?.is_crawler());
    assert_eq!(
        detector.try_set_http_headers([("User-Agent", "Googlebot"), ("From", "")]),
        Err(CrawlerDetectError::InputTooLong { len: 11, max: 10 })
    );
    assert_eq!(detector.get_user_agent(), Some("Googlebot "));
    assert_eq!(
        detector.try_set_user_agent(Some("éééééé")),
        Err(CrawlerDetectError::InputTooLong { len: 12, max: 10 })
    );
    Ok(())
}

#[test]
fn custom_patterns_and_exclusions_work() -> Result<(), CrawlerDetectError> {
    let mut detector = CrawlerDetect::builder()
        .crawlers(["^indexer", "agent-..", r"\d{2}"])
        .exclusions(["noise"])
        .headers([("X-Device", "Indexer/1.0 NOISE"), ("User-Agent", "Googlebot")])
        .ua_http_headers(["X-Device"])
        .build()?;
    assert_eq!(detector.get_ua_http_headers(), &["HTTP_X_DEVICE"]);
    assert_eq!(detector.get_user_agent(), Some("Indexer/1.0 NOISE "));
    assert!(detector.try_is_crawler(None)?);
    assert_eq!(detector.get_matches(), Some("Indexer"));
    assert_eq!(detector.detect("agent-🐈é")?.matches(), Some("agent-�"));
    assert!(detector.detect("agent-🦀\n.")?.is_crawler());
    assert!(!detector.detect("agent-a\n.")?.is_crawler());
    assert!(!detector.detect("Googlebot Yandex")?.is_crawler());
    assert!(!detector.detect("٣١")?.is_crawler());
    assert_eq!(detector.get_user_agent(), Some("Indexer/1.0 NOISE "));
    assert_eq!(detector.get_matches(), Some("Indexer"));
    let empty = CrawlerDetect::builder()
        .crawlers(std::iter::empty::<String>())
        .build()?;
    assert!(!empty.detect("YandexBot")?.is_crawler());
    Ok(())
}

#[test]
fn header_order_and_canonical_collisions() -> Result<(), CrawlerDetectError> {
    let detector = CrawlerDetect::new();
    let result = detector.detect_headers([
        ("From", "Googlebot"),
        ("HTTP_USER_AGENT", "First"),
        ("user-agent", "Final"),
        ("Http-User-Agent", "Ignored"),
    ])?;
    assert_eq!(result.user_agent(), Some("Final Googlebot "));
    assert_eq!(result.matches(), Some("Googlebot"));
    assert_eq!(
        detector
            .detect_headers([("user-agent", Vec::<String>::new())])?
            .user_agent(),
        Some(" ")
    );
    Ok(())
}

#[test]
fn compile_regex_rejects_lookaround() {
    for pattern in [
        r"yandex(?!search)",
        r"(?<=foo)bot",
        r"foo(?=bar)",
        r"(?<!no)bot",
        r"(bot)\1",
    ] {
        assert!(
            matches!(compile_regex(&[pattern]), Err(CrawlerDetectError::InvalidPattern { pattern: invalid, .. }) if invalid == pattern)
        );
        assert!(
            matches!(CrawlerDetect::builder().crawlers([pattern]).build(), Err(CrawlerDetectError::InvalidPattern { pattern: invalid, .. }) if invalid == pattern)
        );
    }
}

#[test]
fn compiled_regex_limit_is_enforced() {
    let limits = Limits::default().with_max_regex_size_bytes(64);
    assert!(matches!(
        CrawlerDetect::builder()
            .limits(limits)
            .crawlers(["a{10000}"])
            .build(),
        Err(CrawlerDetectError::RegexLimitExceeded { .. })
    ));
    assert!(matches!(
        CrawlerDetect::with_limits(limits).detect("Googlebot"),
        Err(CrawlerDetectError::RegexLimitExceeded { .. })
    ));
}

#[test]
fn yandex_negative_lookahead_precedence() -> Result<(), CrawlerDetectError> {
    let detector = CrawlerDetect::new();
    for (input, expected) in [
        ("YandexBot", Some("Yandex")),
        ("YandexSearch", None),
        ("YandexSearch YandexBot", Some("Yandex")),
        ("Googlebot YandexBot", Some("Googlebot")),
        ("🦀YaNdEx", Some("YaNdEx")),
        ("YandexSea", Some("Yandex")),
        ("YandexSearchBot", Some("YandexSearchBot")),
    ] {
        assert_eq!(detector.detect(input)?.matches(), expected, "{input}");
    }
    Ok(())
}

#[test]
fn catch_all_linear_time_and_full_token() -> Result<(), CrawlerDetectError> {
    let detector = CrawlerDetect::new();
    let filler = "a".repeat(8_000);
    assert!(!detector.detect(&filler)?.is_crawler());
    let token = format!("{filler}bot");
    assert_eq!(detector.detect(&token)?.matches(), Some(token.as_str()));
    Ok(())
}

#[test]
fn amazon_cloudfront_is_not_a_crawler() -> Result<(), CrawlerDetectError> {
    assert!(!CrawlerDetect::new().detect("Amazon CloudFront")?.is_crawler());
    Ok(())
}

#[test]
fn builtin_ascii_folding_byte_dots_and_php_trim() -> Result<(), CrawlerDetectError> {
    let detector = CrawlerDetect::new();
    assert_eq!(detector.detect("slacKbot/1.0")?.matches(), Some("bot"));
    assert!(!detector.detect("Go ١.٢ package http")?.is_crawler());
    assert_eq!(detector.detect("x86_🦀éGooglebot")?.matches(), Some("Googlebot"));
    assert_eq!(
        detector.detect(" \t\n\r\0\x0bb0t\x0b\0\r\n\t ")?.matches(),
        Some("b0t")
    );
    assert!(!detector.detect("\x0cb0t\x0c")?.is_crawler());
    Ok(())
}

#[test]
fn exclusion_replacement_preserves_token_boundaries_and_anchors() -> Result<(), CrawlerDetectError> {
    let detector = CrawlerDetect::new();
    for input in [
        "boLinuxt",
        "crLinuxawl",
        "Mozilla/5.0 git/2.0",
        "Mozilla/5.0",
        "   \t\n\r\0\x0b  ",
        "Mozilla/5.0 Safari/537.36 Linux x64",
    ] {
        let detection = detector.detect(input)?;
        assert!(!detection.is_crawler(), "{input}");
        assert_eq!(detection.matches(), None, "{input}");
    }
    for input in ["git/2.0", "  git/2.0", "\tgit/2.0\0"] {
        let detection = detector.detect(input)?;
        assert!(detection.is_crawler(), "{input}");
        assert_eq!(detection.matches(), Some("git/"), "{input}");
    }
    let custom = CrawlerDetect::builder()
        .crawlers(["^internal-indexer"])
        .exclusions(["noise"])
        .build()?;
    assert!(custom.detect("internal-indexer/1.0 noise")?.is_crawler());
    assert!(!custom.detect("noise internal-indexer/1.0")?.is_crawler());
    Ok(())
}

#[test]
fn set_http_headers_rebuilds_user_agent_unless_explicit() -> Result<(), CrawlerDetectError> {
    let mut detector = CrawlerDetect::with_headers([("User-Agent", "Googlebot/2.1")]);
    assert_eq!(detector.get_user_agent(), Some("Googlebot/2.1 "));
    assert!(detector.try_is_crawler(None)?);
    detector.try_set_http_headers([(
        "User-Agent",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:130.0) Gecko/20100101 Firefox/130.0",
    )])?;
    assert_eq!(
        detector.get_user_agent(),
        Some("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:130.0) Gecko/20100101 Firefox/130.0 ")
    );
    assert!(!detector.try_is_crawler(None)?);

    let mut detector = CrawlerDetect::with_headers([("User-Agent", "Googlebot/2.1")]);
    detector.try_set_user_agent(Some("curl/8.4.0"))?;
    detector.try_set_http_headers([(
        "User-Agent",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:130.0) Gecko/20100101 Firefox/130.0",
    )])?;
    assert_eq!(detector.get_user_agent(), Some("curl/8.4.0"));
    detector.try_set_user_agent(None)?;
    assert_eq!(
        detector.get_user_agent(),
        Some("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:130.0) Gecko/20100101 Firefox/130.0 ")
    );
    detector.try_set_http_headers([("User-Agent", "bingbot/2.0")])?;
    assert_eq!(detector.get_user_agent(), Some("bingbot/2.0 "));
    Ok(())
}

#[test]
fn builder_keeps_explicit_user_agent_despite_long_headers() -> Result<(), CrawlerDetectError> {
    // Each header value fits the input limit; together they are 27 bytes.
    let limits = Limits::default().with_max_input_bytes(16);
    let headers = [("User-Agent", "Mozilla/5.0 Fire"), ("From", "googlebot")];
    let mut detector = CrawlerDetect::builder()
        .limits(limits)
        .headers(headers)
        .user_agent("curl/8.4.0")
        .build()?;
    assert_eq!(detector.get_user_agent(), Some("curl/8.4.0"));
    assert!(detector.try_is_crawler(None)?);
    // Without one, the user agent comes from the headers and must fit the limit.
    assert_eq!(
        CrawlerDetect::builder()
            .limits(limits)
            .headers(headers)
            .build()
            .err(),
        Some(CrawlerDetectError::InputTooLong { len: 27, max: 16 })
    );
    Ok(())
}

#[test]
fn upstream_fixture_constants_match_expected_counts_and_invariants() {
    assert_eq!(RAW_CRAWLERS.len(), 1_741);
    assert_eq!(RAW_EXCLUSIONS.len(), 72);
    assert_eq!(RAW_CRAWLERS.first(), Some(&" YLT"));
    assert_eq!(RAW_CRAWLERS.get(1_711), Some(&"Yandex(?!Search)"));
    assert!(
        RAW_CRAWLERS
            .last()
            .is_some_and(|pattern| pattern.starts_with(r"[a-z0-9\-_]*(bot|"))
    );
    assert_eq!(RAW_EXCLUSIONS.first(), Some(&r"Safari\/[\d\.]*"));
    assert_eq!(RAW_EXCLUSIONS.last(), Some(&r"amaya\/[\d\.]+ libwww\/[\d\.]+"));
    assert!(
        RAW_CRAWLERS
            .iter()
            .chain(RAW_EXCLUSIONS)
            .all(|pattern| !pattern.is_empty())
    );
}

#[test]
fn custom_patterns_have_count_and_source_budgets() {
    assert!(matches!(
        compile_regex(&vec!["("; Limits::default().max_patterns() + 1]),
        Err(CrawlerDetectError::TooManyPatterns {
            count: 2049,
            max: 2048
        })
    ));
    let limits = Limits::default().with_max_patterns(1);
    let expected = CrawlerDetectError::TooManyPatterns { count: 2, max: 1 };
    for result in [
        CrawlerDetect::builder()
            .limits(limits)
            .crawlers(["(", "b"])
            .build(),
        CrawlerDetect::builder()
            .limits(limits)
            .crawlers(["a"])
            .exclusions(["(", "b"])
            .build(),
    ] {
        assert!(matches!(result, Err(error) if error == expected));
    }

    let limits = Limits::default().with_max_regex_size_bytes(64);
    let long = "x".repeat(33);
    assert!(matches!(
        CrawlerDetect::builder().limits(limits).crawlers([&long, &long]).build(),
        Err(CrawlerDetectError::RegexLimitExceeded { message }) if message.contains("pattern source")
    ));
}

#[test]
fn custom_alternatives_are_isolated() -> Result<(), CrawlerDetectError> {
    assert!(
        matches!(compile_regex(&["a)", "(b"]), Err(CrawlerDetectError::InvalidPattern { pattern, .. }) if pattern == "a)")
    );
    assert!(
        matches!(CrawlerDetect::builder().exclusions(["a)", "(b"]).build(), Err(CrawlerDetectError::InvalidPattern { pattern, .. }) if pattern == "a)")
    );
    let detector = CrawlerDetect::builder()
        .crawlers(["(?-i)Exact", "fallback"])
        .build()?;
    assert!(!detector.detect("exact")?.is_crawler());
    assert_eq!(detector.detect("FALLBACK")?.matches(), Some("FALLBACK"));

    let compiled = compile_regex(&["(?-i)Exact", "fallback"])?;
    assert_eq!(compiled, "(?:(?:(?-i)Exact)|(?:fallback))");
    let re = regex::bytes::RegexBuilder::new(&compiled)
        .case_insensitive(true)
        .unicode(false)
        .build()
        .expect("compiled regex should build");
    assert!(!re.is_match(b"exact"));
    assert!(re.is_match(b"FALLBACK"));
    Ok(())
}

#[test]
fn builder_stops_consuming_pattern_iterators_at_limit() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let count_consumed = AtomicUsize::new(0);
    let limits = Limits::default().with_max_patterns(2);
    let count_result = CrawlerDetect::builder()
        .limits(limits)
        .crawlers((0..100).map(|i| {
            count_consumed.fetch_add(1, Ordering::Relaxed);
            format!("bot{i}")
        }))
        .build();
    assert_eq!(
        count_result.err(),
        Some(CrawlerDetectError::TooManyPatterns { count: 3, max: 2 })
    );
    assert_eq!(count_consumed.load(Ordering::Relaxed), 3);

    let bytes_consumed = AtomicUsize::new(0);
    // Outer "(?:)" (4) + "(?:xxxx)" (8) = 12; second adds "|(?:xxxx)" (+9 = 21 > 16).
    let byte_limits = Limits::default().with_max_regex_size_bytes(16);
    let byte_result = CrawlerDetect::builder()
        .limits(byte_limits)
        .exclusions((0..100).map(|_| {
            bytes_consumed.fetch_add(1, Ordering::Relaxed);
            "xxxx"
        }))
        .build();
    assert!(matches!(
        byte_result,
        Err(CrawlerDetectError::RegexLimitExceeded { .. })
    ));
    assert_eq!(bytes_consumed.load(Ordering::Relaxed), 2);
}
