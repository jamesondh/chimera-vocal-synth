# /// script
# requires-python = ">=3.10"
# dependencies = ["phonikud-onnx==1.0.6", "tokenizers==0.22.2"]
# ///
"""Read text from stdin and add Hebrew vowel marks with a local Phonikud ONNX model."""

import argparse
import re
import sys
from pathlib import Path

HEBREW_WORD = re.compile(r"[א-ת][א-ת\u0591-\u05bd\u05bf-\u05c2\u05c4\u05c5\u05c7׳״'\"]*")
MARK = re.compile(r"[\u0591-\u05bd\u05bf-\u05c2\u05c4\u05c5\u05c7]")


def merge_points(original: str, prediction: str) -> str:
    """Use predictions only when Hebrew words align, without copying other model output."""
    source_words = list(HEBREW_WORD.finditer(original))
    predicted_words = HEBREW_WORD.findall(prediction.replace("|", ""))
    if [MARK.sub("", word[0]) for word in source_words] != [
        MARK.sub("", word) for word in predicted_words
    ]:
        raise ValueError("Phonikud changed the Hebrew spelling or word boundaries")

    output = []
    offset = 0
    for source, predicted in zip(source_words, predicted_words):
        output.append(original[offset:source.start()])
        # These are Phonikud's extra stress and vocal-sheva marks. The app
        # consumes standard niqqud and applies its own stress and sheva rules.
        standard = predicted.replace("\u05ab", "").replace("\u05bd", "")
        output.append(source[0] if MARK.search(source[0]) else standard)
        offset = source.end()
    output.append(original[offset:])
    return "".join(output)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", required=True, type=Path, help="local Phonikud ONNX file")
    args = parser.parse_args()
    text = sys.stdin.read()
    if any(not MARK.search(word) for word in HEBREW_WORD.findall(text)):
        if not args.model.is_file():
            parser.error(f"model file does not exist: {args.model}")
        from phonikud_onnx import Phonikud

        model = Phonikud(str(args.model))
        # Infer on whole lines to retain context. Preserve the original line
        # if the model changes spelling, since its points may no longer align.
        lines = []
        for number, line in enumerate(text.splitlines(keepends=True), start=1):
            if not any(not MARK.search(word) for word in HEBREW_WORD.findall(line)):
                lines.append(line)
                continue
            try:
                lines.append(merge_points(line, model.add_diacritics(line)))
            except ValueError as error:
                print(f"Line {number} kept as typed: {error}", file=sys.stderr)
                lines.append(line)
        text = "".join(lines)
    sys.stdout.write(text)


if __name__ == "__main__":
    main()
