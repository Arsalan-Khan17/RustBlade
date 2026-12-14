//! Floats as PHP writes them, so pages match Laravel's byte for byte.
//!
//! PHP prints a float in two ways. `echo` and string conversion (`{{ $x }}` in Blade) use the
//! `precision` setting, 14 significant digits; `json_encode` (`@json`, `@js`) uses
//! `serialize_precision` -1, the shortest digits that read back as the same float. Both lay
//! the digits out with `zend_gcvt`: plain notation, or `1.0E+25`-style exponent notation when
//! the exponent is large or small. Checked against PHP 8.5 in tests/laravel-conformance.

/// `value` as PHP's `echo` writes it: 14 significant digits; `E` notation from `1.0E+14` and
/// below `0.0001`; `INF`, `-INF` and `NAN`.
///
/// ```
/// use rustblade_core::number::php_echo;
///
/// assert_eq!(php_echo(1.5), "1.5");
/// assert_eq!(php_echo(2.0), "2");
/// assert_eq!(php_echo(0.1 + 0.2), "0.3");
/// assert_eq!(php_echo(1e25), "1.0E+25");
/// assert_eq!(php_echo(0.00001), "1.0E-5");
/// ```
#[must_use]
pub fn php_echo(value: f64) -> String {
    if value.is_nan() {
        return "NAN".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "INF" } else { "-INF" }.to_owned();
    }
    gcvt(value, Some(14), 14, 'E')
}

/// `value` as PHP's `json_encode` writes it: the shortest digits that read back as `value`;
/// `e` notation from `1.0e+17` and below `0.0001`. JSON has no infinity or NaN: they are
/// `null` here (PHP's `json_encode` fails on them).
///
/// ```
/// use rustblade_core::number::php_json;
///
/// assert_eq!(php_json(1.0), "1");
/// assert_eq!(php_json(0.1 + 0.2), "0.30000000000000004");
/// assert_eq!(php_json(1e25), "1.0e+25");
/// ```
#[must_use]
pub fn php_json(value: f64) -> String {
    if !value.is_finite() {
        return "null".to_owned();
    }
    gcvt(value, None, 17, 'e')
}

/// `zend_gcvt`: `digits` significant digits (`None`: the shortest that round-trip), laid out
/// in plain notation unless the decimal exponent is below -3 or above `limit`.
fn gcvt(value: f64, digits: Option<usize>, limit: i32, exp_char: char) -> String {
    let negative = value.is_sign_negative();
    let value = value.abs();
    // Rust writes correctly rounded digits, as PHP's `zend_dtoa` does: `d.ddde±x`.
    let scientific = match digits {
        Some(digits) => format!("{value:.*e}", digits - 1),
        None => format!("{value:e}"),
    };
    let (mantissa, exponent) = scientific.split_once('e').expect("`e` format");
    let exponent: i32 = exponent.parse().expect("an integer exponent");
    let mut digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if digits == "0" {
        out.push('0');
        return out;
    }
    // `decpt` as zend_dtoa counts it: the value is 0.DIGITS × 10^decpt.
    let decpt = exponent + 1;
    if decpt < -3 || decpt > limit {
        let (first, rest) = digits.split_at(1);
        out.push_str(first);
        out.push('.');
        out.push_str(if rest.is_empty() { "0" } else { rest });
        out.push(exp_char);
        let power = decpt - 1;
        out.push(if power < 0 { '-' } else { '+' });
        out.push_str(&power.unsigned_abs().to_string());
    } else if decpt <= 0 {
        out.push_str("0.");
        for _ in decpt..0 {
            out.push('0');
        }
        out.push_str(&digits);
    } else {
        let decpt = decpt.unsigned_abs() as usize;
        if digits.len() <= decpt {
            out.push_str(&digits);
            out.extend(std::iter::repeat_n('0', decpt - digits.len()));
        } else {
            out.push_str(&digits[..decpt]);
            out.push('.');
            out.push_str(&digits[decpt..]);
        }
    }
    out
}

/// `round($value, $places)` as PHP 8.4 and later compute it: halves away from zero, decided
/// by comparing `value` with the halfway point computed in floating point. That is why
/// `round(1.005, 2)` is `1.01` in PHP, where rounding the exact binary value gives `1.00`.
///
/// ```
/// use rustblade_core::number::php_round;
///
/// assert_eq!(php_round(1.005, 2), 1.01);
/// assert_eq!(php_round(2.5, 0), 3.0);
/// assert_eq!(php_round(-2.5, 0), -3.0);
/// assert_eq!(php_round(1234.5, -2), 1200.0);
/// ```
#[must_use]
pub fn php_round(value: f64, places: i32) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let places = places.clamp(-308, 308);
    let exponent = 10_f64.powi(places.abs());
    let scaled = if places > 0 {
        value * exponent
    } else {
        value / exponent
    };
    let unscale = |integral: f64| {
        if places > 0 {
            integral / exponent
        } else {
            integral * exponent
        }
    };
    let (mut integral, next) = if value >= 0.0 {
        let integral = scaled.floor();
        (integral, integral + 1.0)
    } else {
        let integral = scaled.ceil();
        (integral, integral - 1.0)
    };
    // `0.285 * 100` is `28.499999999999996`: when the next integral is exactly the value,
    // the value is already rounded.
    if unscale(next) == value {
        integral = next;
    }
    // Beyond a double's precision, rounding changes nothing.
    if integral.abs() >= 1e16 {
        return value;
    }
    let edge = unscale(integral + 0.5_f64.copysign(integral)).abs();
    if value.abs() >= edge {
        integral += 1.0_f64.copysign(integral);
    }
    unscale(integral)
}

/// PHP's `number_format($value, $decimals, $decimal_separator, $thousands_separator)`:
/// rounded as [`php_round`] rounds, with the thousands grouped. Checked against PHP 8.5 on
/// 17,620 values.
///
/// ```
/// use rustblade_core::number::number_format;
///
/// assert_eq!(number_format(1234.5, 2, ".", ","), "1,234.50");
/// assert_eq!(number_format(2.675, 2, ",", "."), "2,68");
/// assert_eq!(number_format(1234567.891, 0, ".", " "), "1 234 568");
/// assert_eq!(number_format(-0.004, 2, ".", ","), "0.00");
/// ```
#[must_use]
pub fn number_format(value: f64, decimals: i32, point: &str, thousands: &str) -> String {
    let rounded = php_round(value, decimals);
    let decimals = usize::try_from(decimals.max(0)).unwrap_or(0);
    if !rounded.is_finite() {
        return php_echo(rounded);
    }
    let text = format!("{:.*}", decimals, rounded.abs());
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let mut out = String::new();
    // `-0.00` is `0.00`, as in PHP.
    if rounded < 0.0 && text.bytes().any(|b| matches!(b, b'1'..=b'9')) {
        out.push('-');
    }
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            out.push_str(thousands);
        }
        out.push(digit);
    }
    if decimals > 0 {
        out.push_str(point);
        out.push_str(fraction);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echo_matches_php() {
        // Each expected string is PHP 8.5's `echo` of the value (precision 14).
        for (value, php) in [
            (1.0, "1"),
            (2.5, "2.5"),
            (-3.75, "-3.75"),
            (0.25, "0.25"),
            (0.0, "0"),
            (-0.0, "-0"),
            (0.1 + 0.2, "0.3"),
            (1e14, "1.0E+14"),
            (1e13, "10000000000000"),
            (123_456_789_012_345.0, "1.2345678901234E+14"),
            (1e25, "1.0E+25"),
            (0.0001, "0.0001"),
            (0.00001, "1.0E-5"),
            (1.5e-7, "1.5E-7"),
            (1234.5, "1234.5"),
            (f64::INFINITY, "INF"),
            (f64::NEG_INFINITY, "-INF"),
            (f64::NAN, "NAN"),
        ] {
            assert_eq!(php_echo(value), php, "{value:?}");
        }
    }

    #[test]
    fn number_format_matches_php_on_the_recorded_values() {
        // tests/php-numbers/number_format.tsv: PHP 8.5's output. Not in the published crate.
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/php-numbers/number_format.tsv"
        );
        let Ok(data) = std::fs::read_to_string(path) else {
            return;
        };
        let mut checked = 0;
        for line in data.lines() {
            let mut fields = line.split('\t');
            let (Some(value), Some(decimals), Some(php)) =
                (fields.next(), fields.next(), fields.next())
            else {
                panic!("malformed line {line:?}");
            };
            let value: f64 = value.parse().unwrap();
            let decimals: i32 = decimals.parse().unwrap();
            assert_eq!(
                number_format(value, decimals, ".", ","),
                php,
                "number_format({value:?}, {decimals})"
            );
            checked += 1;
        }
        assert_eq!(checked, 17_620);
    }

    #[test]
    fn json_matches_php() {
        // Each expected string is PHP 8.5's `json_encode` of the value (serialize_precision -1).
        for (value, php) in [
            (1.0, "1"),
            (1.5, "1.5"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1e16, "10000000000000000"),
            (1e17, "1.0e+17"),
            (1e25, "1.0e+25"),
            (0.00001, "1.0e-5"),
            (-0.0, "-0"),
            (f64::NAN, "null"),
        ] {
            assert_eq!(php_json(value), php, "{value:?}");
        }
    }
}
