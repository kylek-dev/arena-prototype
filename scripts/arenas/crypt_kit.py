"""Builds the Candle Crypt's models (ADR 0235) with `model_kit.py`:

    scripts/arenas/crypt.sh [part ...] [--fast]

Parts are in `crypt_cover.py` and `crypt_hall.py`; what each returns is told in `model_kit.py`.
Writes `assets/arenas/candle-crypt/`.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import model_kit  # noqa: E402

model_kit.OUT = model_kit.ROOT / "assets/arenas/candle-crypt"
model_kit.MODULES = ["crypt_cover", "crypt_hall"]

if __name__ == "__main__":
    model_kit.main()
