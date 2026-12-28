#!/usr/bin/env python3
"""Frees disk space in Rust target folders: what no build has used for days.

Usage: scripts/sweep-target.py [--days N] [--delete] [--json] WORKTREE...

Without --delete it only reports. What goes, per profile folder (debug, web...):
  * compiled crates that no Cargo call has looked at for N days (default 3):
    old versions of our crates and of dependencies, other feature sets.
    Cargo reads a crate's fingerprint in every build that uses it, so the
    last read tells the last use (the file system notes it once a day, hence
    at least 2 days);
  * rustc's incremental caches that no build has written for N days.
A wrongly removed file only costs compiling that crate again.

It never touches a folder in use: it takes Cargo's own lock of each profile
folder (as a running build does) and skips the folder when a build has it, and
skips a target folder from which a program is running. Final programs, films,
stills and other files outside those folders are left alone.
"""
import argparse
import fcntl
import json
import os
import re
import shutil
import sys
import time

UNIT = re.compile(r'-([0-9a-f]{16})(?:\.|$)')


def disk(path):
    """Bytes freed by deleting path: a file with other hard links frees none."""
    total = 0
    if os.path.isdir(path) and not os.path.islink(path):
        for root, _, files in os.walk(path):
            total += sum(disk(os.path.join(root, f)) for f in files)
        return total
    try:
        st = os.lstat(path)
    except FileNotFoundError:
        return 0
    return st.st_blocks * 512 if st.st_nlink == 1 else 0


def profiles(target):
    for root, dirs, _ in os.walk(target):
        if '.fingerprint' in dirs:
            yield root
            dirs[:] = []


def running_from(target):
    """Programs started from this target folder, or None if there are none."""
    for pid in filter(str.isdigit, os.listdir('/proc')):
        for what in ('exe', 'cwd'):
            try:
                path = os.readlink(f'/proc/{pid}/{what}')
            except OSError:
                continue
            if path.startswith(target + '/'):
                return f'pid {pid} ({path})'
    return None


def last_use(fingerprint):
    times = [os.stat(fingerprint).st_mtime]
    for entry in os.scandir(fingerprint):
        st = entry.stat()
        times.append(max(st.st_atime, st.st_mtime))
    return max(times)


def sweep(profile, before, delete):
    lock = open(os.path.join(profile, '.cargo-lock'), 'a')
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        return None
    doomed, freed = [], {'crates': 0, 'incremental': 0}
    old, kept = set(), set()
    prints = os.path.join(profile, '.fingerprint')
    for name in os.listdir(prints):
        unit = UNIT.search(name)
        if unit:
            idle = last_use(os.path.join(prints, name)) < before
            (old if idle else kept).add(unit.group(1))
    old -= kept
    for folder in ('.fingerprint', 'build', 'deps'):
        where = os.path.join(profile, folder)
        for name in os.listdir(where) if os.path.isdir(where) else []:
            unit = UNIT.search(name)
            if unit and unit.group(1) in old:
                doomed.append(('crates', os.path.join(where, name)))
    where = os.path.join(profile, 'incremental')
    for name in os.listdir(where) if os.path.isdir(where) else []:
        path = os.path.join(where, name)
        newest = max([os.stat(path).st_mtime] + [e.stat().st_mtime for e in os.scandir(path)])
        if newest < before:
            doomed.append(('incremental', path))
    for kind, path in doomed:
        freed[kind] += disk(path)
        if delete:
            shutil.rmtree(path) if os.path.isdir(path) and not os.path.islink(path) else os.remove(path)
    return freed


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('worktrees', nargs='+')
    parser.add_argument('--days', type=float, default=3)
    parser.add_argument('--delete', action='store_true')
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    if args.days < 2:
        parser.error('--days must be at least 2: the last use is only noted once a day')
    before, rows = time.time() - args.days * 86400, []
    for tree in args.worktrees:
        target = os.path.join(os.path.realpath(tree), 'target')
        if not os.path.isfile(os.path.join(target, 'CACHEDIR.TAG')):
            print(f'{tree}: no Cargo target folder', file=sys.stderr)
            continue
        user = running_from(target)
        if user:
            rows.append({'folder': target, 'skipped': f'in use by {user}'})
            continue
        for profile in sorted(profiles(target)):
            freed = sweep(profile, before, args.delete)
            rows.append({'folder': profile, **(freed or {'skipped': 'a build is running'})})
    if args.json:
        print(json.dumps(rows))
        return
    total = 0
    for row in rows:
        if 'skipped' in row:
            print(f"{'skipped':>9}  {row['folder']}: {row['skipped']}")
            continue
        size = row['crates'] + row['incremental']
        total += size
        if size < 5e7:
            continue
        print(f"{size / 1e9:6.1f} GB  {row['folder']}  (crates {row['crates'] / 1e9:.1f}, incremental {row['incremental'] / 1e9:.1f})")
    print(f"{total / 1e9:6.1f} GB  {'freed' if args.delete else 'would be freed (--delete does it)'}")


if __name__ == '__main__':
    main()
