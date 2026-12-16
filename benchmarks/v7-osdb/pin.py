"""Run a Windows serial control with inherited process affinity."""
import ctypes as C
from pathlib import Path
import runpy
import sys

TOOLS = {"decoder": "v7-qlfc/entropy.py", "extract": "v7-compact-serial/bench.py"}


def pin(cpu):
    kernel = C.WinDLL("kernel32", use_last_error=True)
    current = kernel.GetCurrentProcess
    current.restype = C.c_void_p
    set_mask = kernel.SetProcessAffinityMask
    set_mask.argtypes = (C.c_void_p, C.c_size_t)
    if not 0 <= cpu < C.sizeof(C.c_size_t) * 8:
        raise ValueError("expected a logical CPU in the current processor group")
    if not set_mask(current(), 1 << cpu):
        raise C.WinError(C.get_last_error())


if __name__ == "__main__":
    if len(sys.argv) < 3 or sys.argv[2] not in TOOLS:
        raise SystemExit("Usage: pin.py CPU decoder|extract [benchmark options]")
    path = Path(__file__).resolve().parents[1] / TOOLS[sys.argv[2]]
    pin(int(sys.argv[1]))
    sys.argv = [str(path), *sys.argv[3:]]
    if path.name == "bench.py" and "--repeat" not in sys.argv:
        raise SystemExit("Use --repeat for serial extraction only")
    sys.path.insert(0, str(path.parent))
    runpy.run_path(str(path), run_name="__main__")
