"""Support both the indexed preview and the .qfold v6 writer in paired trials."""
from functools import cache
import subprocess

HEADERS = {".q6lab": b"Q6LAB\r\n\x02", ".qfold": b"QFAR\r\n\x1a\x06"}


@cache
def suffix(cli):
    help_text = subprocess.check_output([cli, "create", "--help"])
    # Previews wrote .q6lab. Released v6 writers offered --v5 until the legacy
    # switches were retired. Current writers advertise the version directly.
    return ".qfold" if b"--v5" in help_text or b"QFold v6" in help_text else ".q6lab"


def validate_header(stream, path):
    if stream.read(8) != HEADERS[path.suffix]:
        raise ValueError(f"Expected indexed QFold v6 in {path}")


def same_payload(first, second):
    # The preview and the candidate have distinct, equal-length signatures.
    with first.open("rb") as a, second.open("rb") as b:
        validate_header(a, first)
        validate_header(b, second)
        while True:
            block = a.read(1 << 20)
            if block != b.read(1 << 20):
                return False
            if not block:
                return True
