//! Redaction helpers for the built-in log reporter.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct RedactionOptions {
    pub mask_usernames: bool,
    pub mask_tokens: bool,
    pub mask_emails: bool,
    pub mask_ips: bool,
}

impl Default for RedactionOptions {
    fn default() -> Self {
        Self {
            mask_usernames: true,
            mask_tokens: true,
            mask_emails: true,
            mask_ips: true,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RedactionStats {
    pub usernames: usize,
    pub tokens: usize,
    pub emails: usize,
    pub ips: usize,
}

impl RedactionStats {
    pub fn total(&self) -> usize {
        self.usernames + self.tokens + self.emails + self.ips
    }

    pub fn merge(&mut self, other: &RedactionStats) {
        self.usernames += other.usernames;
        self.tokens += other.tokens;
        self.emails += other.emails;
        self.ips += other.ips;
    }
}

pub fn redact_text(input: &str, opts: &RedactionOptions) -> (String, RedactionStats) {
    let mut stats = RedactionStats::default();
    let mut text = input.to_string();

    if opts.mask_tokens {
        text = redact_tokens(&text, &mut stats.tokens);
    }
    if opts.mask_usernames {
        text = redact_paths_and_usernames(&text, &mut stats.usernames);
    }
    if opts.mask_emails {
        text = redact_emails(&text, &mut stats.emails);
    }
    if opts.mask_ips {
        text = redact_ips(&text, &mut stats.ips);
    }

    (text, stats)
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'+' | b'/' | b'=')
}

fn redact_tokens(input: &str, count: &mut usize) -> String {
    let prefixes = [
        "github_pat_",
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "sk-proj-",
        "sk-ant-",
        "sk-",
        "eyJhbGci",
    ];
    let kv_keys = [
        "sp_dc=",
        "access_token=",
        "refresh_token=",
        "client_secret=",
        "api_key=",
        "apikey=",
    ];

    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let rest = &input[i..];

        if starts_with_ignore_ascii_case(rest, "bearer ") {
            let after = &rest[7..];
            let tok_len = after.bytes().take_while(|&b| is_token_char(b)).count();
            if tok_len >= 10 {
                out.push_str(&rest[..7]);
                out.push_str("<TOKEN>");
                *count += 1;
                i += 7 + tok_len;
                continue;
            }
        }

        let mut matched_kv = false;
        for key in kv_keys {
            if starts_with_ignore_ascii_case(rest, key) {
                let after = &rest[key.len()..];
                let tok_len = after.bytes().take_while(|&b| is_token_char(b)).count();
                if tok_len >= 6 {
                    out.push_str(&rest[..key.len()]);
                    out.push_str("<SECRET>");
                    *count += 1;
                    i += key.len() + tok_len;
                    matched_kv = true;
                    break;
                }
            }
        }
        if matched_kv {
            continue;
        }

        let mut matched_pref = false;
        for pref in prefixes {
            if rest.starts_with(pref) {
                let tok_len = rest.bytes().take_while(|&b| is_token_char(b)).count();
                if tok_len >= pref.len() + 8 {
                    out.push_str("<TOKEN>");
                    *count += 1;
                    i += tok_len;
                    matched_pref = true;
                    break;
                }
            }
        }
        if matched_pref {
            continue;
        }

        let ch = rest.chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn redact_paths_and_usernames(input: &str, count: &mut usize) -> String {
    let mut text = redact_path_segment(input, "\\Users\\", '\\', count);
    text = redact_path_segment(&text, "/Users/", '/', count);
    text = redact_path_segment(&text, "/home/", '/', count);

    if let Some(user) = std::env::var("USERNAME")
        .ok()
        .or_else(|| std::env::var("USER").ok())
        .filter(|u| u.len() >= 3)
    {
        text = replace_word_case_insensitive(&text, &user, "<USER>", count);
    }
    text
}

fn redact_path_segment(input: &str, marker: &str, sep: char, count: &mut usize) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    let marker_lower = marker.to_ascii_lowercase();

    while let Some(pos) = find_ignore_ascii_case(rest, &marker_lower) {
        out.push_str(&rest[..pos + marker.len()]);
        let after = &rest[pos + marker.len()..];
        let seg_len = after
            .find(|c: char| {
                c == sep
                    || c == '/'
                    || c == '\\'
                    || c.is_whitespace()
                    || matches!(c, '"' | '\'' | ')' | ']' | ',' | ';')
            })
            .unwrap_or(after.len());
        let seg = &after[..seg_len];
        let seg_lower = seg.to_ascii_lowercase();
        let skip = seg.is_empty()
            || seg == "<USER>"
            || matches!(seg_lower.as_str(), "public" | "default" | "all users" | "shared");
        if skip {
            out.push_str(seg);
        } else {
            out.push_str("<USER>");
            *count += 1;
        }
        rest = &after[seg_len..];
    }
    out.push_str(rest);
    out
}

fn replace_word_case_insensitive(input: &str, needle: &str, replacement: &str, count: &mut usize) -> String {
    let needle_lower = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut idx = 0;

    while idx < input.len() {
        let rest = &input[idx..];
        if starts_with_ignore_ascii_case(rest, &needle_lower) {
            let prev_ok = idx == 0
                || !input[..idx]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphanumeric());
            let after_idx = idx + needle.len();
            let next_ok = after_idx >= input.len()
                || !input[after_idx..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphanumeric());
            if prev_ok && next_ok {
                out.push_str(replacement);
                *count += 1;
                idx = after_idx;
                continue;
            }
        }
        let ch = rest.chars().next().unwrap();
        out.push(ch);
        idx += ch.len_utf8();
    }
    out
}

fn redact_emails(input: &str, count: &mut usize) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_end = 0;
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'@' {
            let mut start = i;
            while start > last_end && is_email_local(bytes[start - 1]) {
                start -= 1;
            }
            let mut end = i + 1;
            while end < bytes.len() && is_email_domain(bytes[end]) {
                end += 1;
            }
            let local = &input[start..i];
            let domain = input[i + 1..end].trim_end_matches('.');
            let real_end = i + 1 + domain.len();

            if !local.is_empty()
                && domain.contains('.')
                && domain.len() >= 4
                && domain
                    .rsplit_once('.')
                    .is_some_and(|(_, tld)| tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic()))
            {
                out.push_str(&input[last_end..start]);
                out.push_str("<EMAIL>");
                *count += 1;
                last_end = real_end;
                i = real_end;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&input[last_end..]);
    out
}

fn is_email_local(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

fn is_email_domain(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')
}

fn redact_ips(input: &str, count: &mut usize) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let prev_is_ident = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'.');
            if !prev_is_ident {
                if let Some((ip_len, ip_str)) = parse_ipv4(&input[i..]) {
                    let after_ok = i + ip_len >= bytes.len()
                        || !(bytes[i + ip_len].is_ascii_alphanumeric() || bytes[i + ip_len] == b'.');
                    if after_ok && ip_str != "127.0.0.1" && ip_str != "0.0.0.0" {
                        out.push_str("<IP>");
                        *count += 1;
                        i += ip_len;
                        continue;
                    }
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn parse_ipv4(s: &str) -> Option<(usize, &str)> {
    let mut idx = 0;
    let bytes = s.as_bytes();
    for part in 0..4 {
        let start = idx;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() && idx - start < 3 {
            idx += 1;
        }
        if idx == start {
            return None;
        }
        let num: u16 = s[start..idx].parse().ok()?;
        if num > 255 {
            return None;
        }
        if part < 3 {
            if idx >= bytes.len() || bytes[idx] != b'.' {
                return None;
            }
            idx += 1;
        }
    }
    Some((idx, &s[..idx]))
}

fn starts_with_ignore_ascii_case(haystack: &str, needle_lower: &str) -> bool {
    haystack.len() >= needle_lower.len()
        && haystack.as_bytes()[..needle_lower.len()]
            .iter()
            .zip(needle_lower.as_bytes())
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
}

fn find_ignore_ascii_case(haystack: &str, needle_lower: &str) -> Option<usize> {
    if needle_lower.is_empty() || haystack.len() < needle_lower.len() {
        return None;
    }
    let h = haystack.as_bytes();
    let n = needle_lower.as_bytes();
    for i in 0..=(h.len() - n.len()) {
        if h[i..i + n.len()]
            .iter()
            .zip(n)
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
        {
            return Some(i);
        }
    }
    None
}
