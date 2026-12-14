<?php
// Prints "value<TAB>decimals<TAB>number_format(value, decimals)" for many values, with each
// value written as the shortest decimal that reads back as the same float.
ini_set('serialize_precision', '-1');
mt_srand(20261215);
$values = [0.0, -0.0, 1.005, 2.675, 2.5, 3.5, -2.5, 0.285, 1.0049999999999999, 1234.5, 1234567.891,
    0.1234, 1e15, 1e20, 123456789.125, -0.004, -0.005, 0.5, 1.5, 9.995, 99.995, 0.045, 1.45, 8.325];
for ($i = 0; $i < 3000; $i++) {
    $digits = mt_rand(0, 6);
    $int = mt_rand(0, 1) ? mt_rand(0, 999) : mt_rand(0, 99999999);
    $frac = mt_rand(0, 10 ** $digits - 1);
    $v = (float) ($int . '.' . str_pad((string) $frac, $digits, '0', STR_PAD_LEFT) . (mt_rand(0, 2) ? '5' : ''));
    $values[] = mt_rand(0, 4) ? $v : -$v;
}
for ($i = 0; $i < 500; $i++) { $values[] = mt_rand() / mt_getrandmax() * 10 ** mt_rand(-3, 12); }
foreach ($values as $v) {
    foreach ([0, 1, 2, 3, 4] as $d) {
        echo json_encode($v), "\t", $d, "\t", number_format($v, $d), "\n";
    }
}
