#!/usr/bin/env python3
"""Test whether an EC2 root-volume-task token walk can run in parallel.

DescribeReplaceRootVolumeTasks answers an empty account with several empty
pages per region, each carrying a continuation token. The walk is serial, so
its cost is the sum of the page latencies. This read-only experiment asks
three questions for each region:

1. Does a second walk return the same tokens, byte for byte?
2. Does a token from a finished walk still fetch the same page later?
3. How long do all pages take when they are requested at once?

If the answers are yes, yes and "about one page", a sweep can request every
page of the chain at once with the tokens it saved last time. It accepts a
page only when the page before it returned exactly the token that was used.

    ec2_root_token_replay.py --profile PROFILE us-east-1 us-west-2

Tokens, task IDs and payloads are never printed. Token digests are shortened
SHA-256 values. The AWS CLI start-up time is part of every timing, the same
for serial and parallel requests.
"""
import argparse
import concurrent.futures
import hashlib
import json
import subprocess
import sys
import time

MAX_PAGES = 64


def cli_call(profile):
    def call(region, token):
        command = ['aws', 'ec2', 'describe-replace-root-volume-tasks',
                   '--region', region, '--max-results', '50', '--no-paginate',
                   '--output', 'json', '--no-cli-pager']
        if profile:
            command += ['--profile', profile]
        if token is not None:
            command += ['--next-token', token]
        done = subprocess.run(command, capture_output=True, text=True, check=False)
        if done.returncode != 0:
            lines = done.stderr.strip().splitlines()
            raise RuntimeError(lines[-1] if lines else 'aws exited with an error')
        return json.loads(done.stdout or '{}')
    return call


def fetch(call, region, token):
    """One page: seconds, sorted task IDs and the continuation token."""
    started = time.monotonic()
    body = call(region, token)
    seconds = time.monotonic() - started
    ids = sorted(task.get('ReplaceRootVolumeTaskId', '')
                 for task in body.get('ReplaceRootVolumeTasks', []))
    return seconds, ids, body.get('NextToken') or None


def walk(call, region):
    """Follow the chain from the start. Page N was requested with token N-1."""
    pages, token, seen = [], None, set()
    while len(pages) < MAX_PAGES:
        seconds, ids, following = fetch(call, region, token)
        pages.append({'request': token, 'seconds': seconds, 'ids': ids, 'next': following})
        if following is None:
            return pages
        if following in seen:
            raise RuntimeError('token cycle')
        seen.add(following)
        token = following
    raise RuntimeError('chain exceeded the page budget')


def replay(call, region, pages):
    """Request every page at once with the tokens of a finished walk."""
    started = time.monotonic()
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, len(pages))) as pool:
        futures = [pool.submit(fetch, call, region, page['request']) for page in pages]
        answers = []
        for future in futures:
            try:
                answers.append(future.result())
            except RuntimeError as error:
                answers.append(error)
    elapsed = time.monotonic() - started
    rejected = [str(a) for a in answers if isinstance(a, RuntimeError)]
    same = not rejected and all(
        (ids, following) == (page['ids'], page['next'])
        for (_, ids, following), page in zip(answers, pages))
    slowest = max((a[0] for a in answers if not isinstance(a, RuntimeError)), default=0.0)
    return {'seconds': round(elapsed, 2), 'slowest_page': round(slowest, 2),
            'same': same, 'rejected': rejected}


def digest(token):
    return '-' if token is None else hashlib.sha256(token.encode()).hexdigest()[:10]


def study(call, region, hold, sleep=time.sleep):
    first = walk(call, region)
    second = walk(call, region)
    result = {
        'region': region,
        'pages': len(first),
        'rows': sum(len(page['ids']) for page in first),
        'serial_seconds': round(sum(page['seconds'] for page in first), 2),
        'page_seconds': [round(page['seconds'], 2) for page in first],
        'second_page_seconds': [round(page['seconds'], 2) for page in second],
        'token_bytes': [len(page['next']) for page in first if page['next']],
        'token_digests': [digest(page['next']) for page in first],
        'second_token_digests': [digest(page['next']) for page in second],
        'deterministic': [p['next'] for p in first] == [p['next'] for p in second],
        'same_rows': [p['ids'] for p in first] == [p['ids'] for p in second],
    }
    result['replay_now'] = replay(call, region, first)
    if hold > 0:
        sleep(hold)
        result['replay_after_hold'] = replay(call, region, first)
    usable = result['deterministic'] and result['replay_now']['same'] and (
        hold <= 0 or result['replay_after_hold']['same'])
    result['verdict'] = ('parallel walk is sound here' if usable and len(first) > 1
                         else 'single page, nothing to gain' if len(first) < 2
                         else 'keep the serial walk')
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--profile')
    parser.add_argument('--hold', type=float, default=60.0,
                        help='seconds to wait before the second replay (default 60)')
    parser.add_argument('regions', nargs='+')
    args = parser.parse_args(argv)
    call = cli_call(args.profile)
    failed = False
    with concurrent.futures.ThreadPoolExecutor(max_workers=len(args.regions)) as pool:
        futures = {region: pool.submit(study, call, region, args.hold) for region in args.regions}
        for region, future in futures.items():
            try:
                print(json.dumps(future.result()))
            except RuntimeError as error:
                failed = True
                print(json.dumps({'region': region, 'error': str(error)}))
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
