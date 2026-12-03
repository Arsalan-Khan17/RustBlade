<?php
// Writes php.tsv: number_format results from real PHP, which
// crates/rustblade/tests/number_format.rs checks RustBlade's port against.
//
//   docker run --rm -v "$PWD":/w -w /w composer:2 php tests/fixtures/number_format/generate.php
//
// Each line: number, decimals, decimal separator, thousands separator, result, separated by
// tabs. The number is `i:<int>`, `f:<float>` (shortest round-trip form, or NAN/INF/-INF) or
// `s:<numeric string, percent-encoded>`. `~` means the argument is omitted.
ini_set('serialize_precision', '-1');

function token($value): string {
    if (is_int($value)) return 'i:' . $value;
    if (is_string($value)) return 's:' . rawurlencode($value);
    if (is_nan($value)) return 'f:NAN';
    if (is_infinite($value)) return $value > 0 ? 'f:INF' : 'f:-INF';
    return 'f:' . var_export($value, true);
}

$cases = [];
$add = function ($number, $decimals = null, $point = null, $thousands = null) use (&$cases) {
    $args = [$number];
    if ($decimals !== null || $point !== null || $thousands !== null) $args[] = $decimals ?? 0;
    if ($point !== null || $thousands !== null) $args[] = $point ?? '.';
    if ($thousands !== null) $args[] = $thousands;
    $result = number_format(...$args);
    $cases[] = implode("\t", [
        token($number),
        count($args) > 1 ? (string) $args[1] : '~',
        count($args) > 2 ? $args[2] : '~',
        count($args) > 3 ? $args[3] : '~',
        $result,
    ]);
};

// Edge cases: PHP's rounding corrections, halves, signs, zero, huge and tiny values.
$floats = [0.0, -0.0, 0.5, 1.5, 2.5, -0.5, -1.5, 0.4, -0.4, -0.04, 1.005, 2.675, 1.955, 0.285,
    1.45, 5.055, 1234.5678, -1234.5678, 0.1 + 0.2, 1e15 + 0.3, 4503599627370495.5,
    4503599627370496.0, 9007199254740993.0, 1e16, 1e20, 1.7976931348623157e308,
    5e-324, 1e-7, 123456789.98765433, 999.995, 999999.9999, -999.995, NAN, INF, -INF,
    9.223372036854775807e18, -9.223372036854775808e18, 1.0000000000000002, 0.1, 0.7];
foreach ($floats as $f) {
    foreach ([null, 0, 1, 2, 3, 5, 10, 17, 20, -1, -2, -5, -16, -20, 23, 25, 330] as $d) {
        $add($f, $d);
    }
}
$ints = [0, 1, -1, 5, 15, 25, 149, 150, -150, 999, 1000, 123456789, -123456789,
    PHP_INT_MAX, PHP_INT_MIN, 4999999999999999999, 5000000000000000000];
foreach ($ints as $i) {
    foreach ([null, 0, 2, -1, -2, -3, -18, -19, -20, -25] as $d) {
        $add($i, $d);
    }
}
// Separators, including multi-character and empty ones.
foreach ([1234567.891, -1234567.891, 1234567, 12, 0.5] as $n) {
    foreach ([[',', '.'], [' ', ','], ['', ''], ["'", '.'], ['&nbsp;', ','], ['::', '٫']] as [$t, $p]) {
        $add($n, 2, $p, $t);
        $add($n, 0, $p, $t);
    }
}
// Numeric strings, as database decimals arrive.
foreach (['12.50', ' 7 ', "\t3.14159\n", '1e3', '+5', '.5', '5.', '-0', '-0.0', '1234567',
    '00012', '1.5e-3', '-9223372036854775808', '9223372036854775808', '1E+2'] as $s) {
    $add($s, 2);
    $add($s);
}

// Random values over many magnitudes, with a fixed seed.
mt_srand(20261203);
for ($n = 0; $n < 3000; $n++) {
    $magnitude = mt_rand(-12, 20);
    $value = (mt_rand() / mt_getrandmax()) * (10 ** $magnitude) * (mt_rand(0, 1) ? 1 : -1);
    if ($n % 7 == 0) {
        $value = round($value, mt_rand(0, 4)) + (mt_rand(0, 1) ? 0.005 : 0.0005);
    }
    $add($value, mt_rand(-4, 12));
}
for ($n = 0; $n < 500; $n++) {
    $add(mt_rand(PHP_INT_MIN, PHP_INT_MAX) >> mt_rand(0, 60), mt_rand(-20, 4));
}

file_put_contents(__DIR__ . '/php.tsv', 'PHP ' . PHP_VERSION . "\n" . implode("\n", $cases) . "\n");
echo count($cases) . " cases from PHP " . PHP_VERSION . "\n";
