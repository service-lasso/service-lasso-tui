//! Check decimal magnitude before serde's binary floating point conversion.
//! Go's operator/v2 decoder applies this bound to every numeric token.
const MAX: &str = "9007199254740991";
fn safe(spelling: &str) -> bool {
    let body = spelling.strip_prefix('-').unwrap_or(spelling);
    let (coefficient, exponent) = match body.find(['e', 'E']) {
        Some(at) => {
            let Ok(exponent) = body[at + 1..].parse::<f64>() else {
                return false;
            };
            if !exponent.is_finite() {
                return false;
            }
            (&body[..at], exponent)
        }
        None => (body, 0.),
    };
    let fractional = coefficient
        .find('.')
        .map_or(0, |at| coefficient.len() - at - 1);
    let digits: String = coefficient.chars().filter(|c| *c != '.').collect();
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return true;
    }
    let width = digits.len() as f64 + exponent - fractional as f64;
    if width != 16. {
        return width < 16.;
    }
    let mut integer = digits.chars().take(16).collect::<String>();
    while integer.len() < 16 {
        integer.push('0');
    }
    match integer.as_str().cmp(MAX) {
        std::cmp::Ordering::Less => true,
        std::cmp::Ordering::Greater => false,
        std::cmp::Ordering::Equal => digits
            .as_bytes()
            .get(16..)
            .is_none_or(|rest| rest.iter().all(|b| *b == b'0')),
    }
}
pub(super) fn admitted(raw: &[u8]) -> bool {
    let mut at = 0;
    let mut quoted = false;
    while at < raw.len() {
        match raw[at] {
            b'\\' if quoted => {
                at += 2;
                continue;
            }
            b'"' => quoted = !quoted,
            b'-' | b'0'..=b'9' if !quoted => {
                let start = at;
                at += 1;
                while at < raw.len()
                    && matches!(raw[at], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
                {
                    at += 1;
                }
                let Ok(token) = std::str::from_utf8(&raw[start..at]) else {
                    return false;
                };
                if !safe(token) {
                    return false;
                }
                continue;
            }
            _ => {}
        }
        at += 1;
    }
    true
}
