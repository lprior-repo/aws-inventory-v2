import argparse
from collections import namedtuple
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RULE = 'tokio_test_non_unit_return'
Finding = namedtuple('Finding', 'path line column name return_type')


def _skip_ws_comments(text, i):
    while i < len(text):
        if text[i] in ' \t\r\n':
            i += 1
        elif text[i:i + 2] == '//':
            end = text.find('\n', i)
            i = len(text) if end < 0 else end + 1
        elif text[i:i + 2] == '/*':
            depth = 1
            i += 2
            while i < len(text) and depth:
                if text[i:i + 2] == '/*':
                    depth += 1
                    i += 2
                elif text[i:i + 2] == '*/':
                    depth -= 1
                    i += 2
                else:
                    i += 1
        else:
            break
    return i


def _skip_string(text, i):
    i += 1
    while i < len(text):
        if text[i] == '\\':
            i += 2
        elif text[i] == '"':
            return i + 1
        else:
            i += 1
    return len(text)


def _raw_string_end(text, i):
    j = i + (2 if text[i] == 'b' else 1)
    hashes = 0
    while j < len(text) and text[j] == '#':
        hashes += 1
        j += 1
    if j >= len(text) or text[j] != '"':
        return None
    delimiter = '"' + '#' * hashes
    end = text.find(delimiter, j + 1)
    return len(text) if end < 0 else end + len(delimiter)


def _skip_raw_string(text, i):
    end = _raw_string_end(text, i)
    return len(text) if end is None else end


def _is_raw_string_start(text, i):
    if text[i] == 'r' and (i + 1 >= len(text) or text[i + 1] == '"' or text[i + 1] == '#'):
        return True
    return text[i] == 'b' and i + 2 < len(text) and text[i + 1] == 'r' and (text[i + 2] == '"' or text[i + 2] == '#')


def _is_char_literal(text, i):
    return text[i] == "'" and i + 2 < len(text) and (text[i + 2] == "'" or (text[i + 1] == '\\' and i + 3 < len(text) and text[i + 3] == "'"))


def _skip_char_or_lifetime(text, i):
    if _is_char_literal(text, i):
        return i + 3 if text[i + 1] != '\\' else i + 4
    return i + 1


def _skip_token(text, i):
    if text[i:i + 2] == '//':
        end = text.find('\n', i)
        return len(text) if end < 0 else end + 1
    if text[i:i + 2] == '/*':
        depth = 1
        i += 2
        while i < len(text) and depth:
            if text[i:i + 2] == '/*':
                depth += 1
                i += 2
            elif text[i:i + 2] == '*/':
                depth -= 1
                i += 2
            else:
                i += 1
        return i
    if text[i] == '"':
        return _skip_string(text, i)
    if _is_raw_string_start(text, i):
        return _skip_raw_string(text, i)
    if text[i] == "'":
        return _skip_char_or_lifetime(text, i)
    return i + 1


def _word_at(text, i, word):
    return text[i:i + len(word)] == word and (i + len(word) >= len(text) or not (text[i + len(word)].isalnum() or text[i + len(word)] == '_'))


def _parse_tokio_test(text, i):
    j = _skip_ws_comments(text, i + 2)
    if not _word_at(text, j, 'tokio'):
        return None
    j = _skip_ws_comments(text, j + 5)
    if text[j:j + 2] != '::':
        return None
    j = _skip_ws_comments(text, j + 2)
    if not _word_at(text, j, 'test'):
        return None
    j = _skip_ws_comments(text, j + 4)
    if j < len(text) and text[j] == ']':
        return j + 1
    if j < len(text) and text[j] == '(':
        depth = 1
        j += 1
        while j < len(text) and depth:
            if text[j] == '(':
                depth += 1
                j += 1
            elif text[j] == ')':
                depth -= 1
                j += 1
            else:
                j = _skip_token(text, j)
        j = _skip_ws_comments(text, j)
        return j + 1 if j < len(text) and text[j] == ']' else j
    return None


def _skip_attribute(text, i):
    depth = 1
    j = i + 2
    while j < len(text) and depth:
        if text[j] == '[':
            depth += 1
            j += 1
        elif text[j] == ']':
            depth -= 1
            j += 1
        else:
            j = _skip_token(text, j)
    return j


def _parse_fn_header(text, start):
    i = _skip_ws_comments(text, start)
    if _word_at(text, i, 'pub'):
        i = _skip_ws_comments(text, i + 3)
        if i < len(text) and text[i] == '(':
            depth = 1
            i += 1
            while i < len(text) and depth:
                if text[i] == '(':
                    depth += 1
                    i += 1
                elif text[i] == ')':
                    depth -= 1
                    i += 1
                else:
                    i = _skip_token(text, i)
            i = _skip_ws_comments(text, i)
    if not _word_at(text, i, 'async'):
        return None
    i = _skip_ws_comments(text, i + 5)
    if not _word_at(text, i, 'fn'):
        return None
    i = _skip_ws_comments(text, i + 2)
    if i >= len(text) or not (text[i].isalpha() or text[i] == '_'):
        return None
    name_start = i
    while i < len(text) and (text[i].isalnum() or text[i] == '_'):
        i += 1
    name = text[name_start:i]
    i = _skip_ws_comments(text, i)
    if i >= len(text) or text[i] != '(':
        return None
    depth = 1
    i += 1
    while i < len(text) and depth:
        if text[i] == '(':
            depth += 1
            i += 1
        elif text[i] == ')':
            depth -= 1
            i += 1
        else:
            i = _skip_token(text, i)
    header_start = i
    while i < len(text) and text[i] not in '{;':
        i = _skip_token(text, i)
    header = text[header_start:i]
    return_type = None
    k = 0
    while k < len(header):
        if header[k:k + 2] == '->':
            rest = header[k + 2:]
            if ' where ' in rest:
                rest = rest.split(' where ', 1)[0]
            return_type = rest.strip()
            break
        k = _skip_token(header, k) if header[k] in '"\'#' else k + 1
    return name, return_type, i


def _is_unit(return_type):
    return return_type is not None and ''.join(return_type.split()) in ('()', 'Unit')


def findings_for_text(text, path='test.rs'):
    findings = []
    i = 0
    while i < len(text):
        if text[i:i + 2] == '//':
            end = text.find('\n', i)
            i = len(text) if end < 0 else end + 1
        elif text[i:i + 2] == '/*':
            depth = 1
            i += 2
            while i < len(text) and depth:
                if text[i:i + 2] == '/*':
                    depth += 1
                    i += 2
                elif text[i:i + 2] == '*/':
                    depth -= 1
                    i += 2
                else:
                    i += 1
        elif text[i] == '"':
            i = _skip_string(text, i)
        elif _is_raw_string_start(text, i):
            i = _skip_raw_string(text, i)
        elif text[i] == "'":
            i = _skip_char_or_lifetime(text, i)
        elif text[i] == '#' and i + 1 < len(text) and text[i + 1] == '[':
            attribute_end = _parse_tokio_test(text, i)
            if attribute_end is None:
                i = _skip_attribute(text, i)
                continue
            j = attribute_end
            while True:
                j = _skip_ws_comments(text, j)
                if j + 1 < len(text) and text[j] == '#' and text[j + 1] == '[':
                    j = _skip_attribute(text, j)
                else:
                    break
            header = _parse_fn_header(text, j)
            if header is not None:
                name, return_type, header_end = header
                if return_type is not None and not _is_unit(return_type):
                    line = text.count('\n', 0, i) + 1
                    column = i - text.rfind('\n', 0, i)
                    findings.append(Finding(path, line, column, name, return_type))
                i = header_end + 1 if header_end < len(text) else len(text)
            else:
                i = attribute_end
        else:
            i += 1
    return findings


def scan_file(path):
    return findings_for_text(Path(path).read_text(encoding='utf-8', errors='replace'), str(path))


def scan_root(root):
    root = Path(root)
    findings = []
    for path in sorted(root.rglob('*.rs')):
        if 'target' in path.parts or '.git' in path.parts:
            continue
        findings.extend(scan_file(path))
    return findings


def main(argv=None):
    parser = argparse.ArgumentParser()
    parser.add_argument('--root', default=str(ROOT))
    args = parser.parse_args(argv)
    root = Path(args.root)
    findings = scan_file(root) if root.is_file() else scan_root(root)
    for finding in findings:
        print(f'{finding.path}:{finding.line}: {RULE}: async fn {finding.name} -> {finding.return_type}')
    print(f'total: {len(findings)} findings')
    return 1 if findings else 0


if __name__ == '__main__':
    sys.exit(main())
