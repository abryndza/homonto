# /// script
# requires-python = ">=3.10"
# dependencies = ["pillow"]
# ///
"""Draws a mouse pointer on the longest still frame of a GIF recorded with tui-test."""

import argparse

from PIL import Image, ImageDraw

# Pixels of a terminal cell at `--zoom 1.5`.
CELL = (30, 63)
SHAPE = [(0, 0), (0, 16), (4, 12.5), (6.5, 18.5), (9, 17.4), (6.5, 11.5), (11.5, 11.5)]
SHAPE_SCALE = 3
MOVE_STEPS = 12
STEP_MS = 50
MIN_STOP_MS = 600


def cell(text):
    column, row = text.split(",")
    return int(column), int(row)


def parse_args():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source")
    parser.add_argument("target")
    parser.add_argument("--cols", type=int, required=True)
    parser.add_argument("--rows", type=int, required=True)
    parser.add_argument("--to", type=cell, action="append", required=True, metavar="COLUMN,ROW")
    return parser.parse_args()


def read_frames(path):
    """Every frame as a whole picture, with its time in milliseconds."""
    frames = []
    with Image.open(path) as gif:
        for index in range(gif.n_frames):
            gif.seek(index)
            frames.append((gif.convert("RGB"), gif.info["duration"]))
    return frames


def center(position, size, grid):
    """The middle of a cell in pixels. The space around the grid is the same on both sides."""
    pixels = []
    for index, length, count, cell_length in zip(position, size, grid, CELL):
        margin = (length - count * cell_length) / 2
        pixels.append(margin + (index + 0.5) * cell_length)
    return tuple(pixels)


def with_pointer(picture, tip):
    picture = picture.copy()
    outline = [(tip[0] + SHAPE_SCALE * x, tip[1] + SHAPE_SCALE * y) for x, y in SHAPE]
    ImageDraw.Draw(picture).polygon(outline, fill="white", outline="black", width=3)
    return picture


def main():
    args = parse_args()
    frames = read_frames(args.source)
    still = max(range(len(frames)), key=lambda index: frames[index][1])
    picture, duration = frames[still]

    grid = (args.cols, args.rows)
    start = center((args.cols - 10, args.to[0][1] - 5), picture.size, grid)
    tips = [start] + [center(position, picture.size, grid) for position in args.to]

    moving = len(args.to) * MOVE_STEPS * STEP_MS
    stop = (duration - moving) // len(tips)
    if stop < MIN_STOP_MS:
        raise SystemExit(
            f"the longest still part is {duration} ms, "
            f"needs {moving + MIN_STOP_MS * len(tips)} ms: record a longer pause"
        )

    drawn = [(with_pointer(picture, start), stop)]
    for origin, goal in zip(tips, tips[1:]):
        for step in range(1, MOVE_STEPS + 1):
            part = step / MOVE_STEPS
            tip = tuple(a + (b - a) * part for a, b in zip(origin, goal))
            drawn.append((with_pointer(picture, tip), STEP_MS + (stop if part == 1 else 0)))
    after = [(with_pointer(later, tips[-1]), time) for later, time in frames[still + 1 :]]

    result = frames[:still] + drawn + after
    # The colors of a terminal fit in 128; dithering would blur the text.
    pictures = [p.quantize(colors=128, dither=Image.Dither.NONE) for p, _ in result]
    pictures[0].save(
        args.target,
        save_all=True,
        append_images=pictures[1:],
        duration=[time for _, time in result],
        loop=0,
        optimize=False,
    )
    print(f"pointer from frame {still}, stops of {stop} ms, {len(result)} frames")


if __name__ == "__main__":
    main()
