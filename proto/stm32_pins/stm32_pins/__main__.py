"""Command line: python -m stm32_pins SOURCE_DIR OUT_FILE --commit SHA"""

import argparse
from pathlib import Path

from stm32_pins.convert import convert, read_chips


def main() -> None:
    parser = argparse.ArgumentParser(prog="stm32_pins", description="Write the STM32 pin function data")
    parser.add_argument("source", type=Path, help="a copy of stm32-data-generated (holds data/chips/*.json)")
    parser.add_argument("out", type=Path, help="the file to write")
    parser.add_argument("--commit", required=True, help="the commit of the source, for the header")
    args = parser.parse_args()
    chips = read_chips(args.source)
    text = convert(chips, args.commit)
    args.out.write_text(text, encoding="utf-8")
    print(f"{args.out}: {len(chips)} chips, {len(text.encode())} bytes")


if __name__ == "__main__":
    main()
