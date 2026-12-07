#!/usr/bin/env python3
"""Counts the public items of `rustblade` whose documentation has no code example.

`rustblade` includes what it re-exports from `rustblade-core`, so both crates' rustdoc JSON
is read:

    cargo +nightly rustdoc -p rustblade --all-features -- -Z unstable-options --output-format json
    cargo +nightly rustdoc -p rustblade-core --all-features -- -Z unstable-options --output-format json
    python3 scripts/count-examples.py target/doc --check

Counted: modules, structs, enums, traits, functions, macros, type aliases, constants,
statics, inherent methods, and the items of the crate's own traits. Not counted:
`#[doc(hidden)]` items, enum variants, struct fields, and the methods of trait
implementations (`fmt` in `impl Display`), which the trait documents.

An item has an example when its documentation contains a fenced code block. With --check,
the script fails if any item has none.
"""
import argparse
import json
import os
import sys

KINDS = {'module', 'struct', 'enum', 'trait', 'function', 'macro', 'type_alias', 'constant',
         'static', 'proc_macro', 'assoc_const', 'assoc_type'}


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('doc_dir', help='the directory holding rustblade.json and rustblade_core.json')
    parser.add_argument('--check', action='store_true', help='fail if any item has no example')
    args = parser.parse_args()

    docs = {}
    for name in ('rustblade', 'rustblade_core'):
        with open(os.path.join(args.doc_dir, f'{name}.json'), encoding='utf-8') as file:
            docs[name] = json.load(file)

    def kind_of(item):
        inner = item['inner']
        return next(iter(inner)) if isinstance(inner, dict) else inner

    def hidden(item):
        text = json.dumps(item.get('attrs', []))
        return 'hidden' in text and 'doc' in text

    def has_example(item):
        return '```' in (item.get('docs') or '')

    def find(crate, item_id):
        """The item `item_id` of `crate`'s JSON, following ids of the other crate."""
        doc = docs[crate]
        item = doc['index'].get(str(item_id))
        if item is not None:
            return crate, item
        path = doc['paths'].get(str(item_id))
        if path is None:
            return None
        other = doc['external_crates'].get(str(path['crate_id']), {}).get('name')
        if other not in docs:
            return None
        target = docs[other]
        for iid, candidate in target['paths'].items():
            if candidate['path'] == path['path'] and candidate['crate_id'] == 0 \
                    and iid in target['index']:
                return other, target['index'][iid]
        return None

    seen, found = set(), {}

    def record(path, item):
        found.setdefault('::'.join(path), has_example(item))

    def visit(crate, item, path):
        key = (crate, item['id'])
        if key in seen or hidden(item):
            return
        seen.add(key)
        kind = kind_of(item)
        inner = item['inner'][kind] if isinstance(item['inner'], dict) else None
        if kind == 'use':
            target = find(crate, inner['id']) if inner.get('id') is not None else None
            if target is None:
                return
            if inner.get('is_glob'):
                c, module = target
                for child in module['inner'][kind_of(module)].get('items', []):
                    child = find(c, child)
                    if child:
                        visit(child[0], child[1], path[:-1] + [child[1].get('name') or '?'])
            else:
                visit(target[0], target[1], path[:-1] + [inner['name']])
            return
        if kind in KINDS:
            record(path, item)
        if kind == 'module':
            for child in inner['items']:
                child = find(crate, child)
                if child:
                    visit(child[0], child[1], path + [child[1].get('name') or '?'])
        if kind == 'trait':
            for child in inner['items']:
                child = find(crate, child)
                if child and not hidden(child[1]):
                    record(path + [child[1]['name']], child[1])
        if kind in ('struct', 'enum'):
            for impl_id in inner.get('impls', []):
                impl = find(crate, impl_id)
                if not impl:
                    continue
                c, impl = impl
                body = impl['inner']['impl']
                if body.get('trait') is not None or body.get('is_synthetic') \
                        or body.get('blanket_impl'):
                    continue
                for child in body['items']:
                    child = find(c, child)
                    if child and not hidden(child[1]) and child[1].get('visibility') == 'public':
                        record(path + [child[1]['name']], child[1])

    root = docs['rustblade']['index'][str(docs['rustblade']['root'])]
    visit('rustblade', root, ['rustblade'])

    missing = sorted(path for path, example in found.items() if not example)
    print(f'rustblade: {len(found)} public items, {len(found) - len(missing)} with an example, '
          f'{len(missing)} without')
    for path in missing:
        print(f'  no example: {path}')
    if args.check and missing:
        sys.exit(1)


if __name__ == '__main__':
    main()
