# /// script
# requires-python = ">=3.10"
# dependencies = ["pillow"]
# ///
"""Puts the first frame of a GIF, the last one, and each that stays for a while on one picture."""

import argparse

from PIL import Image

from pointer import read_frames

LONG_MS = 400
COLUMNS = 2
GAP = 16


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source")
    parser.add_argument("target")
    args = parser.parse_args()

    frames = read_frames(args.source)
    ends = (0, len(frames) - 1)
    shown = [i for i, (_, time) in enumerate(frames) if time >= LONG_MS or i in ends]

    width, height = (length // 2 for length in frames[0][0].size)
    rows = -(-len(shown) // COLUMNS)
    size = (COLUMNS * (width + GAP) - GAP, rows * (height + GAP) - GAP)
    sheet = Image.new("RGB", size, "gray")
    for place, index in enumerate(shown):
        row, column = divmod(place, COLUMNS)
        picture = frames[index][0].resize((width, height), Image.Resampling.LANCZOS)
        sheet.paste(picture, (column * (width + GAP), row * (height + GAP)))
        print(f"row {row}, column {column}: frame {index}, {frames[index][1]} ms")
    sheet.save(args.target)


if __name__ == "__main__":
    main()
