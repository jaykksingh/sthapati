//! Indian number formatting: lakh and crore digit grouping.

/// Groups the integer digits as 12,34,567.
fn group_digits(digits: &str) -> String {
    if digits.len() <= 3 {
        return digits.to_string();
    }
    let (head, last3) = digits.split_at(digits.len() - 3);
    let mut parts: Vec<&str> = Vec::new();
    let mut rest = head;
    while rest.len() > 2 {
        let (a, b) = rest.split_at(rest.len() - 2);
        parts.push(b);
        rest = a;
    }
    if !rest.is_empty() {
        parts.push(rest);
    }
    parts.reverse();
    format!("{},{}", parts.join(","), last3)
}

/// Rounds to whole rupees and groups the digits: 2793998 -> "27,93,998".
pub(crate) fn inr(v: f64) -> String {
    let r = v.round();
    let sign = if r < 0.0 { "-" } else { "" };
    format!("{sign}{}", group_digits(&format!("{:.0}", r.abs())))
}

/// Like [`inr`] with `places` decimals: 1234.5 -> "1,234.5".
pub(crate) fn group_decimal(v: f64, places: usize) -> String {
    let s = format!("{:.*}", places, v.abs());
    let (int, frac) = match s.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (s.as_str(), None),
    };
    let sign = if v < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') {
        "-"
    } else {
        ""
    };
    match frac {
        Some(f) => format!("{sign}{}.{f}", group_digits(int)),
        None => format!("{sign}{}", group_digits(int)),
    }
}

/// 2793998 -> "₹27.94 lakh"; 1.25 crore and up -> "₹1.25 crore"; below a lakh -> "₹45,000".
pub(crate) fn lakh(v: f64) -> String {
    let a = v.abs();
    let sign = if v < 0.0 { "-" } else { "" };
    if a >= 1e7 {
        format!("{sign}₹{:.2} crore", a / 1e7)
    } else if a >= 1e5 {
        format!("{sign}₹{:.2} lakh", a / 1e5)
    } else {
        format!("{sign}₹{}", inr(a))
    }
}
