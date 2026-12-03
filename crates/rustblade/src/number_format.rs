//! `number_format`, ported from PHP 8.5 (`ext/standard/math.c`: `PHP_FUNCTION(number_format)`,
//! `_php_math_number_format_ex`, `_php_math_number_format_long` and `_php_math_round`), so
//! migrated templates print the same digits. `tests/number_format.rs` checks it against
//! values PHP 8.5 produced.

use rustblade_core::Value;

/// The most decimals accepted. PHP pads any number with zeros; a limit keeps one call from
/// allocating gigabytes before the render's output limit applies.
const MAX_DECIMALS: i64 = 1000;

/// The helper: `number_format(number, decimals = 0, decimal_separator = '.',
/// thousands_separator = ',')`.
pub(crate) fn helper(args: &[Value]) -> Result<Value, String> {
    if args.is_empty() || args.len() > 4 {
        return Err(format!(
            "`number_format` takes 1 to 4 arguments, not {}",
            args.len()
        ));
    }
    let decimals = match args.get(1) {
        None | Some(Value::Null) => 0,
        Some(Value::Int(decimals)) => *decimals,
        Some(other) => {
            return Err(format!(
                "`number_format` expects whole decimals, not {}",
                other.type_name()
            ));
        }
    };
    if decimals > MAX_DECIMALS {
        return Err(format!(
            "`number_format` prints at most {MAX_DECIMALS} decimals, not {decimals}"
        ));
    }
    let separator = |index: usize, default: &'static str| -> Result<String, String> {
        match args.get(index) {
            None | Some(Value::Null) => Ok(default.to_owned()),
            Some(Value::Str(text)) => Ok(text.to_string()),
            Some(Value::Html(html)) => Ok(html.as_str().to_owned()),
            Some(other) => Err(format!(
                "`number_format` expects a separator string, not {}",
                other.type_name()
            )),
        }
    };
    let point = separator(2, ".")?;
    let thousands = separator(3, ",")?;
    let text = match number(&args[0])? {
        Number::Int(value) => format_long(value, decimals, &point, &thousands),
        Number::Float(value) => format_float(value, decimals, &point, &thousands),
    };
    Ok(Value::from(text))
}

enum Number {
    Int(i64),
    Float(f64),
}

/// The number argument, as PHP's `Z_PARAM_NUMBER` accepts it in a template: an integer, a
/// float, or a numeric string such as `"12.50"` (database decimals often arrive as strings).
fn number(value: &Value) -> Result<Number, String> {
    match value {
        Value::Int(value) => Ok(Number::Int(*value)),
        Value::Float(value) => Ok(Number::Float(*value)),
        Value::Str(text) => numeric_string(text)
            .ok_or_else(|| format!("`number_format` expects a number, not the string {text:?}")),
        other => Err(format!(
            "`number_format` expects a number, not {}",
            other.type_name()
        )),
    }
}

/// PHP's numeric strings: optional surrounding whitespace, then an integer or a decimal
/// number with an optional exponent. No `inf`, `nan` or hexadecimal.
fn numeric_string(text: &str) -> Option<Number> {
    let text = text.trim_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
    let body = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    let valid_mantissa =
        digits(whole) && digits(fraction) && !(whole.is_empty() && fraction.is_empty());
    let valid_exponent = exponent.is_none_or(|exponent| {
        let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        !exponent.is_empty() && digits(exponent)
    });
    if !valid_mantissa || !valid_exponent {
        return None;
    }
    if exponent.is_none() && !mantissa.contains('.') {
        if let Ok(value) = text.parse::<i64>() {
            return Some(Number::Int(value));
        }
    }
    text.parse::<f64>().ok().map(Number::Float)
}

/// `pow(10, power)`, exact for 0–22 as PHP's lookup table is.
fn pow10(power: i32) -> f64 {
    if (0..=22).contains(&power) {
        // Exact: every power of ten up to 1e22 is a double.
        [
            1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
            1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
        ][power as usize]
    } else {
        10f64.powf(f64::from(power))
    }
}

/// `_php_math_round(value, places, PHP_ROUND_HALF_UP)`.
fn php_round(value: f64, places: i32) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    if places == 0 && value == value.trunc() {
        return value;
    }
    let places = places.max(i32::MIN + 1);
    let exponent = pow10(places.abs());
    let scale = |x: f64| {
        if places > 0 {
            x * exponent
        } else {
            x / exponent
        }
    };
    let unscale = |x: f64| {
        if places > 0 {
            x / exponent
        } else {
            x * exponent
        }
    };

    // The integral part, corrected when floating-point error made it one too small
    // (0.285 * 1e10 is 2849999999.9999995).
    let (mut integral, next) = if value >= 0.0 {
        let integral = scale(value).floor();
        (integral, integral + 1.0)
    } else {
        let integral = scale(value).ceil();
        (integral, integral - 1.0)
    };
    if unscale(next) == value {
        integral = next;
    }
    if integral.abs() >= 1e16 {
        return value;
    }

    // PHP_ROUND_HALF_UP: away from zero from the half-way point.
    let edge = unscale(integral + 0.5f64.copysign(integral)).abs();
    if value.abs() >= edge {
        integral += 1.0f64.copysign(integral);
    }

    if places.abs() < 23 {
        unscale(integral)
    } else {
        // PHP: snprintf("%15fe%d") and strtod, as simple division would be inexact.
        let text = format!("{integral:15.6}e{}", -i64::from(places));
        match text.trim().parse::<f64>() {
            Ok(rounded) if rounded.is_finite() => rounded,
            _ => value,
        }
    }
}

/// Inserts `thousands` every three digits from the right of `digits`.
fn group(digits: &str, thousands: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 * thousands.len());
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push_str(thousands);
        }
        out.push(digit);
    }
    out
}

/// `_php_math_number_format_ex`: a float.
fn format_float(value: f64, decimals: i64, point: &str, thousands: &str) -> String {
    // PHP_FUNCTION(number_format): a whole float of 2^52 or more that fits an integer takes
    // the exact integer path. 2^63 is exact as a double.
    let fits_i64 = (-(2f64.powi(63))..2f64.powi(63)).contains(&value);
    if value.abs() >= 2f64.powi(52) && fits_i64 {
        #[allow(clippy::cast_possible_truncation)]
        return format_long(value as i64, decimals, point, thousands);
    }
    #[allow(clippy::cast_possible_truncation)]
    let places = decimals.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;

    let mut negative = value < 0.0;
    let magnitude = if negative { -value } else { value };
    let rounded = php_round(magnitude, places);
    let decimals = usize::try_from(places.max(0)).unwrap_or(0);

    // `%.*F`: NaN and infinity print as words, without a sign, and end the formatting.
    if rounded.is_nan() {
        return "nan".to_owned();
    }
    if rounded.is_infinite() {
        return "inf".to_owned();
    }
    // PHP's printf gives at most 318 decimals (number_format pads the rest with zeros) and
    // prints zero without a sign, so `-0.0` gives `0`. `rounded` is otherwise non-negative.
    let printed = format!("{:.*}", decimals.min(318), rounded.abs());
    if negative && rounded == 0.0 {
        negative = false;
    }
    let (whole, fraction) = printed.split_once('.').unwrap_or((&printed, ""));

    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&group(whole, thousands));
    if decimals > 0 {
        out.push_str(point);
        out.push_str(fraction);
        out.extend(std::iter::repeat_n('0', decimals - fraction.len()));
    }
    out
}

/// `_php_math_number_format_long`: an integer, rounded exactly for negative decimals.
fn format_long(value: i64, decimals: i64, point: &str, thousands: &str) -> String {
    const POWERS: [u64; 20] = [
        1,
        10,
        100,
        1_000,
        10_000,
        100_000,
        1_000_000,
        10_000_000,
        100_000_000,
        1_000_000_000,
        10_000_000_000,
        100_000_000_000,
        1_000_000_000_000,
        10_000_000_000_000,
        100_000_000_000_000,
        1_000_000_000_000_000,
        10_000_000_000_000_000,
        100_000_000_000_000_000,
        1_000_000_000_000_000_000,
        10_000_000_000_000_000_000,
    ];
    let mut negative = value < 0;
    let mut magnitude = value.unsigned_abs();
    if decimals < 0 {
        match usize::try_from(decimals.unsigned_abs())
            .ok()
            .and_then(|power| POWERS.get(power))
        {
            None => magnitude = 0,
            Some(&power) => {
                let rest = magnitude % power;
                magnitude /= power;
                magnitude = if rest >= power / 2 {
                    magnitude.wrapping_mul(power).wrapping_add(power)
                } else {
                    magnitude.wrapping_mul(power)
                };
            }
        }
        if magnitude == 0 {
            negative = false;
        }
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&group(&magnitude.to_string(), thousands));
    if let Ok(decimals) = usize::try_from(decimals) {
        if decimals > 0 {
            out.push_str(point);
            out.extend(std::iter::repeat_n('0', decimals));
        }
    }
    out
}
