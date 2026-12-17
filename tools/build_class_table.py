#!/usr/bin/env python3
"""Builds Skinner's class table: Steam's readable class names, each with the hash it has in Steam's UI now.

Since Steam's UI is built with Vite (December 2026), its scripts carry only class hashes, no names. The names come
from the last webpack build, where every CSS module still maps names to hashes, and are carried over to the Vite
build by matching the two builds' CSS rules and the order of each module's classes in the scripts. Vite keeps a
class's hash from one build to the next, so the table needs rebuilding only when Steam adds or reworks classes.

    build_class_table.py unpack <package .zip.vz> <dir>
        unpacks a Steam client package (as listed in a client manifest, served by client-update.steamstatic.com)
    build_class_table.py build <webpack steamui> <vite steamui> <names.json> <overrides.json> > classes.json
        names.json: the name history of the webpack hashes (https://api.deckthemes.com/stable.json, the names skins
        already use); overrides.json: {name: hash} checked by hand where the matching finds nothing
"""
import glob
import io
import json
import lzma
import re
import struct
import sys
import zipfile
from collections import Counter, defaultdict
from pathlib import Path

NEW_HASH = re.compile(r'\.(_?[\w-]{11}-)(?![\w-])')
NEW_HASH_VALUE = re.compile(r'_?[\w-]{11}-')
OLD_HASH = re.compile(r'\.(-?[_a-zA-Z][\w-]{15,})')
OLD_HASH_VALUE = re.compile(r'[\w-]{16,}')
LAYOUT_WORDS = {'justify-content', 'align-content', 'align-items', 'justify-items', 'place-content', 'place-items'}


def unpack(package, target):
    data = Path(package).read_bytes()
    props = data[7:12]
    size = struct.unpack('<I', data[-6:-2])[0]
    lzma_filter = {
        'id': lzma.FILTER_LZMA1,
        'dict_size': struct.unpack('<I', props[1:5])[0],
        'lc': props[0] % 9,
        'lp': props[0] % 45 // 9,
        'pb': props[0] // 45,
    }
    raw = lzma.LZMADecompressor(lzma.FORMAT_RAW, filters=[lzma_filter]).decompress(data[12:-10], max_length=size)
    zipfile.ZipFile(io.BytesIO(raw)).extractall(target)


class Build:
    def __init__(self, root, hash_pattern, plain=frozenset()):
        self.root = Path(root)
        self.hash_pattern = hash_pattern
        self.plain = plain
        self.rules = [rule for f in sorted(self.root.glob('css/*.css')) for rule in self._rules(f.read_text())]

    def hashes_in(self, selector):
        return [h for h in self.hash_pattern.findall(selector) if h not in self.plain]

    def skeleton(self, selector, known):
        def replace(match):
            h = match.group(1)
            if h in self.plain:
                return match.group(0)
            return '.=' + known[h] if h in known else '.§'
        return self.hash_pattern.sub(replace, selector)

    def _rules(self, css):
        out = []
        for context, selectors, body in parse_css(css):
            values = value_tokens(body)
            for selector in split_selectors(selectors):
                hashes = self.hashes_in(selector)
                if hashes:
                    out.append({'context': context, 'selector': selector, 'hashes': hashes, 'values': values})
        return out


def parse_css(css):
    out = []

    def block_end(start):
        depth, quote, i = 0, None, start
        while i < len(css):
            c = css[i]
            if quote:
                if c == '\\':
                    i += 2
                    continue
                if c == quote:
                    quote = None
            elif c in '"\'':
                quote = c
            elif c == '{':
                depth += 1
            elif c == '}':
                if depth == 0:
                    return i
                depth -= 1
            i += 1
        return len(css)

    def walk(start, end, context):
        i = start
        while i < end:
            brace = css.find('{', i, end)
            if brace < 0:
                return
            head = re.sub(r'/\*.*?\*/', '', css[i:brace], flags=re.S).strip()
            close = block_end(brace + 1)
            if head.startswith(('@media', '@supports', '@container', '@layer')):
                walk(brace + 1, close, context + (re.sub(r'\s+', '', head),))
            elif not head.startswith('@'):
                out.append((context, re.sub(r'\s*([>+~,])\s*', r'\1', re.sub(r'\s+', ' ', head)), css[brace + 1:close]))
            i = close + 1

    walk(0, len(css), ())
    return out


def split_selectors(selectors):
    parts, depth, current = [], 0, ''
    for c in selectors:
        depth += (c == '(') - (c == ')')
        if c == ',' and depth == 0:
            parts.append(current)
            current = ''
        else:
            current += c
    return parts + [current]


def value_tokens(body):
    """What a declaration block sets, in a form both minifiers agree on (order, shorthands, colours, zeros)."""
    tokens = set()
    body = re.sub(r'/\*.*?\*/', '', body, flags=re.S).replace('!important', ' important ')
    for match in re.finditer(r'#[0-9a-fA-F]{3,8}\b|rgba?\([^)]*\)|var\(--[\w-]+|--[\w-]+|-?\d*\.?\d+[a-z%]*|[a-z][a-z-]+', body):
        token = match.group(0).lower()
        if token.startswith(('#', 'rgb')):
            token = colour(token)
        elif re.fullmatch(r'-?\d*\.?\d+[a-z%]*', token):
            number, unit = re.fullmatch(r'(-?\d*\.?\d+)([a-z%]*)', token).groups()
            token = f'{float(number):g}{unit if float(number) else ""}'
        tokens.add(token)
    return frozenset(tokens - LAYOUT_WORDS)


def colour(token):
    if token.startswith('#'):
        h = token[1:]
        if len(h) in (3, 4):
            h = ''.join(c * 2 for c in h)
        r, g, b = (int(h[i:i + 2], 16) for i in (0, 2, 4))
        alpha = int(h[6:8], 16) / 255 if len(h) == 8 else 1
    else:
        parts = re.findall(r'-?\d*\.?\d+%?', token)
        if len(parts) < 3:
            return token
        r, g, b = (float(p) for p in parts[:3])
        a = parts[3] if len(parts) > 3 else '1'
        alpha = float(a[:-1]) / 100 if a.endswith('%') else float(a)
    return f'c{round(r)},{round(g)},{round(b)},{round(alpha, 2)}'


def webpack_modules(root):
    """Each CSS module of the webpack build: its exported values (class hashes, keyframes, constants) in order."""
    modules = []
    for f in Path(root).glob('*.js'):
        text = f.read_text(errors='replace')
        for _, _, body in re.findall(r'(\d+):\(?(\w+)\)?=>\{(?:"use strict";)?\2\.exports=\{([^{}]*)\}\}', text):
            modules.append([v for _, _, v in re.findall(r'(?:"([^"]+)"|([\w$]+)):"([^"]*)"', body)])
    return modules


def vite_runs(root):
    """Runs of consecutive constants in the Vite build: what is left of a CSS module once unused classes are gone."""
    runs = []
    for f in Path(root).glob('*.js'):
        text = f.read_text(errors='replace')
        for match in re.finditer(r'(?:[\w$]+=`[^`]*`,)+[\w$]+=`[^`]*`', text):
            values = re.findall(r'=`([^`]*)`', match.group(0))
            if any(NEW_HASH_VALUE.fullmatch(v) for v in values):
                runs.append(values)
    return runs


class Matcher:
    def __init__(self, old_root, new_root):
        new_css = ''.join(f.read_text() for f in Path(new_root).glob('css/*.css'))
        old_css = ''.join(f.read_text() for f in Path(old_root).glob('css/*.css'))
        self.plain = frozenset(re.findall(r'\.([_a-zA-Z][\w-]*)', new_css))
        self.keyframes = frozenset(re.findall(r'@keyframes ([\w-]+)', old_css))
        self.old = Build(old_root, OLD_HASH, self.plain)
        self.new = Build(new_root, NEW_HASH)
        self.modules = webpack_modules(old_root)
        self.runs = vite_runs(new_root)
        self.mapping = {}

    def taken(self):
        return {v: k for k, v in self.mapping.items()}

    def by_skeleton(self, build, rules, known, with_values):
        groups = defaultdict(list)
        for rule in rules:
            key = (rule['context'], build.skeleton(rule['selector'], known), rule['values'] if with_values else None)
            groups[key].append(rule)
        return groups

    def unique_rules(self):
        """Rules that are one of a kind on both sides pair up their classes one by one."""
        taken = self.taken()
        old = self.by_skeleton(self.old, self.old.rules, self.mapping, True)
        new = self.by_skeleton(self.new, self.new.rules, {v: v for v in taken}, True)
        votes = defaultdict(Counter)
        for key, olds in old.items():
            news = new.get(key)
            if len(olds) == 1 and news and len(news) == 1 and len(olds[0]['hashes']) == len(news[0]['hashes']):
                for a, b in zip(olds[0]['hashes'], news[0]['hashes']):
                    votes[a][b] += 1
        return self.accept({a: c for a, c in votes.items() if len(c) == 1 or c.most_common(2)[0][1] > c.most_common(2)[1][1]},
                           lambda c: c.most_common(1)[0][0])

    def shared_candidates(self, with_values):
        """A class takes the one candidate left in every rule it appears in."""
        taken = self.taken()
        old = self.by_skeleton(self.old, self.old.rules, self.mapping, with_values)
        new = self.by_skeleton(self.new, self.new.rules, {v: v for v in taken}, with_values)
        candidates = {}
        for key, olds in old.items():
            news = new.get(key)
            if not news:
                continue
            for rule in olds:
                for position, h in enumerate(rule['hashes']):
                    if h in self.mapping:
                        continue
                    found = {n['hashes'][position] for n in news if len(n['hashes']) == len(rule['hashes'])} - set(taken)
                    candidates[h] = candidates[h] & found if h in candidates else found
        return self.accept({h: c for h, c in candidates.items() if len(c) == 1}, lambda c: next(iter(c)))

    def module_order(self):
        """Within a module the Vite build keeps the webpack order: classes between two matched ones pair up in turn."""
        taken = self.taken()
        where = {v: i for i, module in enumerate(self.modules) for v in module}
        added = 0
        for run in self.runs:
            modules = Counter(where[taken[v]] for v in run if v in taken and taken[v] in where)
            if not modules:
                continue
            here = set(run)
            module = [v for v in self.modules[modules.most_common(1)[0][0]]
                      if v not in self.keyframes and not (v in self.mapping and self.mapping[v] not in here)
                      and (OLD_HASH_VALUE.fullmatch(v) or v in here)]
            run = [v for v in run if NEW_HASH_VALUE.fullmatch(v) or v in module]
            position = {v: j for j, v in enumerate(module)}
            anchors = [(-1, -1)]
            for i, v in enumerate(run):
                if v in taken and taken[v] in position:
                    anchors.append((i, position[taken[v]]))
                elif not NEW_HASH_VALUE.fullmatch(v) and module.count(v) == 1:
                    anchors.append((i, position[v]))
            anchors.append((len(run), len(module)))
            ordered = [anchors[0]]
            for a in sorted(set(anchors))[1:]:
                if a[0] > ordered[-1][0] and a[1] > ordered[-1][1]:
                    ordered.append(a)
            for (n0, o0), (n1, o1) in zip(ordered, ordered[1:]):
                if n1 - n0 != o1 - o0:
                    continue
                for nv, ov in zip(run[n0 + 1:n1], module[o0 + 1:o1]):
                    if (NEW_HASH_VALUE.fullmatch(nv) and OLD_HASH_VALUE.fullmatch(ov) and ov not in self.plain
                            and ov not in self.mapping and nv not in taken):
                        self.mapping[ov] = nv
                        taken[nv] = ov
                        added += 1
        return added

    def similar_rules(self, threshold=0.5, margin=0.15, window=80):
        """Rules whose values only roughly agree, near where the class's module mates ended up."""
        taken = self.taken()
        for i, rule in enumerate(self.new.rules):
            rule['index'] = i
        placed = defaultdict(list)
        for rule in self.new.rules:
            for h in rule['hashes']:
                placed[h].append(rule['index'])
        where = {v: i for i, module in enumerate(self.modules) for v in module}
        new = self.by_skeleton(self.new, self.new.rules, {v: v for v in taken}, False)
        appearances = defaultdict(list)
        for rule in self.old.rules:
            for position, h in enumerate(rule['hashes']):
                appearances[h].append((rule, position))
        scores = {}
        for h, rules in appearances.items():
            if h in self.mapping or h not in where:
                continue
            near = [i for v in self.modules[where[h]] if v in self.mapping for i in placed.get(self.mapping[v], [])]
            if not near:
                continue
            low, high = min(near) - window, max(near) + window
            score = defaultdict(float)
            for rule, position in rules:
                key = (rule['context'], self.old.skeleton(rule['selector'], self.mapping), None)
                for candidate in new.get(key, []):
                    if not low <= candidate['index'] <= high or len(candidate['hashes']) != len(rule['hashes']):
                        continue
                    b = candidate['hashes'][position]
                    if b in taken:
                        continue
                    similarity = len(rule['values'] & candidate['values']) / max(1, len(rule['values'] | candidate['values']))
                    if similarity >= threshold:
                        score[b] += similarity
            ranked = sorted(score.items(), key=lambda x: -x[1])
            if ranked and (len(ranked) == 1 or ranked[1][1] <= ranked[0][1] * (1 - margin)):
                scores[h] = ranked[0][0]
        return self.accept(scores, lambda b: b)

    def accept(self, found, pick):
        taken = set(self.mapping.values())
        added = 0
        for a, value in found.items():
            b = pick(value)
            if a not in self.mapping and b not in taken:
                self.mapping[a] = b
                taken.add(b)
                added += 1
        return added

    def run(self):
        while self.unique_rules():
            pass
        for _ in range(20):
            found = self.module_order() + self.shared_candidates(True) + self.similar_rules()
            if not found and not self.shared_candidates(False):
                break
        return self.mapping


def build(old_root, new_root, names_file, overrides_file):
    mapping = Matcher(old_root, new_root).run()
    names = json.loads(Path(names_file).read_text())
    overrides = json.loads(Path(overrides_file).read_text())
    table = {}
    for key, history in names.items():
        current = next((overrides[n] for n in history if n in overrides), None)
        current = current or next((mapping[v] for v in history if v in mapping), None)
        if current:
            table[key] = history + [current]
    return table


if __name__ == '__main__':
    command, *args = sys.argv[1:] or ['help']
    if command == 'unpack' and len(args) == 2:
        unpack(*args)
    elif command == 'build' and len(args) == 4:
        json.dump(build(*args), sys.stdout, separators=(',', ':'))
    else:
        sys.exit(__doc__)
