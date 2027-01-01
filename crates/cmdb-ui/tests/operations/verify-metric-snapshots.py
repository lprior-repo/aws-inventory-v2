#!/usr/bin/env python3
"""Check collection outcome metric layout in Makepad text snapshots."""

from __future__ import annotations

import json
import re
import sys
from dataclasses import dataclass
from itertools import combinations
from pathlib import Path
from typing import NoReturn


CAPTIONS = ("Complete", "Partial", "Inaccessible", "Unsupported", "Failed", "Unobserved")
COUNTS = {caption: "2" if caption == "Unobserved" else "1" for caption in CAPTIONS}
BUTTON = re.compile(r'^#\S+ button(?: "((?:[^"\\]|\\.)*)")? [\w-]+(?:,[\w-]+)* (\d+),(\d+) (\d+)x(\d+)$')
TEXT = re.compile(r'^#\S+ static_text "((?:[^"\\]|\\.)*)" (\d+),(\d+) (\d+)x(\d+)$')
WINDOW = re.compile(r'^#\S+ window .* (\d+)x(\d+)$')


@dataclass(frozen=True)
class Box:
    x: int
    y: int
    width: int
    height: int

    @property
    def right(self) -> int:
        return self.x + self.width

    @property
    def bottom(self) -> int:
        return self.y + self.height

    def contains(self, other: Box) -> bool:
        return (
            self.x <= other.x < other.right <= self.right
            and self.y <= other.y < other.bottom <= self.bottom
        )


def fail(path: Path, message: str) -> NoReturn:
    raise ValueError(f"{path}: {message}")


def verify(
    path: Path,
    expected_size: tuple[int, int],
    title_text: str = "222222222222/eu-west-1 ec2:DescribeInstances",
    issue_text: str = "HTTP 404",
    status: str = "2 failed or partial checks · oldest first",
) -> None:
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except OSError as error:
        fail(path, f"cannot read snapshot: {error}")

    window_sizes = [tuple(map(int, match.groups())) for line in lines if (match := WINDOW.match(line))]
    if window_sizes != [expected_size]:
        fail(path, f"expected one {expected_size[0]}x{expected_size[1]} window, found {window_sizes}")

    buttons: list[tuple[str | None, Box]] = []
    texts: list[tuple[str, Box]] = []
    for line in lines:
        if match := BUTTON.match(line):
            name, *coords = match.groups()
            buttons.append((json.loads(f'"{name}"') if name is not None else None, Box(*map(int, coords))))
        elif match := TEXT.match(line):
            label, *coords = match.groups()
            texts.append((json.loads(f'"{label}"'), Box(*map(int, coords))))

    viewport = Box(0, 0, *expected_size)
    for caption in CAPTIONS:
        named_buttons = [box for name, box in buttons if name == caption]
        if len(named_buttons) != 1:
            fail(path, f"expected exactly one button named {caption!r}, found {len(named_buttons)}")
        button = named_buttons[0]
        if not viewport.contains(button):
            fail(path, f"{caption!r} button extends outside the viewport")
        caption_boxes = [box for label, box in texts if label == caption and button.contains(box)]
        if len(caption_boxes) != 1:
            fail(path, f"{caption!r} button should contain exactly one matching caption, found {len(caption_boxes)}")
        caption_box = caption_boxes[0]

        expected_count = COUNTS[caption]
        count_boxes = [
            box for label, box in texts
            if label == expected_count and button.contains(box) and box.x == caption_box.x
        ]
        if len(count_boxes) != 1:
            fail(path, f"{caption!r} tile should contain exactly one aligned count of {expected_count}, found {len(count_boxes)}")
        count = count_boxes[0]
        gap = caption_box.y - count.bottom
        if not 1 <= gap <= 12:
            fail(path, f"{caption!r} count/caption spacing is {gap}px; expected 1-12px with no overlap")
        if count.x - button.x < 4 or button.right - max(count.right, caption_box.right) < 4:
            fail(path, f"{caption!r} count or caption lacks a practical in-card inset")

    tiles = [box for name, box in buttons if name in CAPTIONS]
    for first, second in combinations(tiles, 2):
        if (first.x < second.right and second.x < first.right
                and first.y < second.bottom and second.y < first.bottom):
            fail(path, "collection metric buttons overlap")

    if any("hidden-sentinel" in line.lower() for line in lines):
        fail(path, "raw provider detail leaked into the operations snapshot")

    def visible_text(value: str) -> Box:
        matches = [box for label, box in texts if label == value and viewport.contains(box)]
        if len(matches) != 1:
            fail(path, f"expected one visible {value!r} label, found {len(matches)}")
        return matches[0]

    controls = []
    for name in ("No endpoint", "DNS failures"):
        matches = [box for label, box in buttons if label == name]
        if len(matches) != 1 or not viewport.contains(matches[0]):
            fail(path, f"expected a single visible {name!r} control")
        controls.append(matches[0])
    left, right = sorted(controls, key=lambda box: box.x)
    if left.right > right.x or abs(left.y - right.y) > 2:
        fail(path, "endpoint and DNS filters must sit side by side without overlap")
    if max(left.bottom, right.bottom) > visible_text(status).y:
        fail(path, "filters overlap the result count")

    title = visible_text(title_text)
    issue = visible_text(issue_text)
    meta = visible_text("Never completed · sweep-24")
    if title.bottom > issue.y or abs(issue.y - meta.y) > 2 or issue.right > meta.x:
        fail(path, "failure hint must sit beside the sweep details below the check name")

    print(f"{path.name}: all six collection metrics and the inline failure hint fit")


def main() -> int:
    if len(sys.argv) != 7:
        print(f"usage: {Path(sys.argv[0]).name} COMPACT WIDE EXCLUDED_WIDE DNS_WIDE EXCLUDED_COMPACT DNS_COMPACT", file=sys.stderr)
        return 2
    try:
        verify(Path(sys.argv[1]), (1100, 760))
        verify(Path(sys.argv[2]), (1440, 900))
        for index, size in ((3, (1440, 900)), (5, (1100, 760))):
            verify(Path(sys.argv[index]), size,
                   "222222222222/eu-west-1 lambda:ListFunctions",
                   "No reviewed endpoint", "1 skipped check · oldest first")
            verify(Path(sys.argv[index + 1]), size,
                   "222222222222/us-east-1 lambda:ListEventSourceMappings",
                   "DNS lookup failed", "1 DNS failure check · oldest first")
    except ValueError as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
