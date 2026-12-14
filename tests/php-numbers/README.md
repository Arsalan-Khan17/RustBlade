# PHP number formatting, for comparison

`number_format.tsv` is PHP 8.5.13's `number_format($value, $decimals)` for 3,524 values and 0–4 decimals (17,620 lines: value as the shortest decimal that reads back as the same float, decimals, PHP's result). `number_format.php` generates it, with a fixed seed:

```sh
docker run --rm -v "$PWD/tests/php-numbers":/nf composer:2 sh -c "php /nf/number_format.php > /nf/number_format.tsv"
```

`rustblade_core::number`'s tests check `number_format` and `php_round` against every line.
