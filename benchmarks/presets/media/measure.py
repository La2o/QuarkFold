"""Bound v6 cross-frame copy opportunities without writing input or restored files."""
import argparse
import csv
import subprocess
import sys
from pathlib import Path

MIB = 1 << 20


def packets(data):
    """Read complete video chunks from the first flat RIFF AVI movi list."""
    if data[:4] != b"RIFF" or data[8:12] != b"AVI ":
        raise ValueError("Input is not RIFF AVI")
    pos = 12
    while pos + 12 <= len(data):
        size = int.from_bytes(data[pos + 4:pos + 8], "little")
        if data[pos:pos + 4] == b"LIST" and data[pos + 8:pos + 12] == b"movi":
            break
        pos += 8 + size + size % 2
    else:
        raise ValueError("Missing movi list")
    # A partial capture can advertise an open-ended list.
    end = min(len(data), pos + 8 + size)
    pos += 12
    while pos + 8 <= end:
        tag = data[pos:pos + 4]
        size = int.from_bytes(data[pos + 4:pos + 8], "little")
        pos += 8
        if pos + size > end:
            return
        if tag == b"LIST":
            raise ValueError("Nested AVI lists are not supported")
        if tag[:2].isdigit() and tag[2:] in (b"dc", b"db") and size:
            yield pos, size
        pos += size + size % 2


def packet_stats(parts, frame):
    seen = {}
    last_frame = -1
    pending = set()
    count = size = substantial = repeated = repeats = eligible = offset = 0
    for part in parts:
        for at, n in packets(part):
            count += 1
            size += n
            substantial += n >= 4096
            payload = part[at:at + n]
            current, start = divmod(at + offset, frame)
            if current != last_frame:
                for key in pending:
                    seen[key] = last_frame
                pending.clear()
                last_frame = current
            prior = seen.get(payload, -1)
            if payload in seen:
                repeats += 1
                repeated += n
            if n >= 4096 and start + n <= frame:
                if prior >= 0 and 1 <= current - prior <= 8:
                    eligible += n
                pending.add(payload)
            seen.setdefault(payload, -1)
        offset += len(part)
    return count, size, substantial, repeats, repeated, eligible


def admitted(raw):
    if len(raw) < 8192:
        return False
    for i in (1, 3, 5, 7):
        p = (len(raw) - 1024) * i // 8
        if len(set(raw[p:p + 1024])) >= 237:
            return True
    return False


def markers(raw):
    end = len(raw) - 8
    at = 0
    found = False
    while (at := raw.find(b"\xd3", at, end)) != -1:
        yield raw[at:at + 8], at
        found = True
        at += 512
    if not found:
        raise ValueError("An admitted frame would require the FastCDC fallback")
    yield raw[end:], end


def marker_stats(data, frame):
    """Simulate the Balanced binary marker search, before patch selection."""
    matches = copied = candidates = 0
    prior = []
    for pos in range(0, len(data), frame):
        current = data[pos:pos + frame]
        index = {}
        if admitted(current):
            candidates += 1
            limit = 0
            for word, at in markers(current):
                index.setdefault(word, at)
                if at < limit:
                    continue
                for source, words in reversed(prior):
                    if word not in words:
                        continue
                    origin = words[word]
                    left, right = 0, 8
                    while at - left > limit and origin > left:
                        if current[at - left - 1] != source[origin - left - 1]:
                            break
                        left += 1
                    while at + right < len(current) and origin + right < len(source):
                        if current[at + right] != source[origin + right]:
                            break
                        right += 1
                    if left + right >= 4096:
                        matches += 1
                        copied += left + right
                        limit = at + right
                        break
        prior.append((current, index))
        prior = prior[-8:]
    return candidates, matches, copied


def load_files(paths):
    parts = []
    total = 0
    for p in paths:
        if p.is_symlink() or not p.is_file():
            raise ValueError("Expected ordinary input files")
        with p.open("rb") as source:
            data = source.read(128 * MIB - total + 1)
        total += len(data)
        if total > 128 * MIB:
            raise ValueError("Select at most 128 MiB per group")
        parts.append(data)
    if not total:
        raise ValueError("Empty sample")
    return parts


def measure(kind, files, command, out):
    parts = load_files(files)
    total = sum(map(len, parts))
    if kind == "avi":
        for frame in (2, 4):
            out.writerow([kind, len(parts), total, frame, *packet_stats(parts, frame * MIB)])
        return
    if not command:
        for frame in (2, 4):
            out.writerow([kind, len(parts), total, frame, *marker_stats(b"".join(parts), frame * MIB)])
        return
    output = subprocess.run(command, input=b"".join(parts), capture_output=True, check=True)
    for row in csv.reader(output.stdout.decode("ascii").splitlines()):
        out.writerow([kind, len(parts), total, *map(int, row)])


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("mode", choices=["avi", "markers", "spans"])
    p.add_argument("--probe", type=Path)
    p.add_argument("--video", type=Path, required=True)
    p.add_argument("--binary", type=Path)
    args = p.parse_args()
    if args.mode == "spans" and not args.probe:
        p.error("Pass the compiled --probe in spans mode")
    if args.mode == "avi" and args.binary:
        p.error("AVI packet analysis cannot include binaries")
    if args.mode != "spans" and args.probe:
        p.error("Use --probe only in spans mode")
    out = csv.writer(sys.stdout, lineterminator="\n")
    prefix = ["dataset", "files", "input_bytes", "frame_mib"]
    if args.mode == "avi":
        out.writerow(prefix + ["video_packets", "packet_bytes", "at_least_4096",
                               "repeat_packets", "repeat_bytes", "eligible_repeat_bytes"])
    elif args.mode == "markers":
        out.writerow(prefix + ["admitted_frames", "matches", "copied_bytes"])
    else:
        out.writerow(prefix + ["min_copy", "grid", "span", "both_aligned_hits",
                               "any_source_hits", "covered_bytes"])
    for root, suffixes, kind in [(args.video, {".avi"}, "avi"), (args.binary, {".exe", ".dll"}, "binary")]:
        if root:
            files = sorted((p for p in root.rglob("*") if p.suffix.lower() in suffixes),
                           key=lambda p: tuple(x.lower() for x in p.relative_to(root).parts))
            measure(kind if args.mode == "avi" else kind + "_stream", files,
                    [args.probe.resolve()] if args.probe else [], out)


if __name__ == "__main__":
    main()
