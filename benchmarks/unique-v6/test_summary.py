"""In-memory checks with toy numbers only. Does not run a benchmark."""
import csv
from io import StringIO
from summary import COLUMNS, MIB, parse, summarize, write

# Separate files, unequal sample counts, reversed order and a varying length.
def trials(name, cpus, n):
    data = StringIO()
    w = csv.writer(data)
    w.writerow(COLUMNS)
    for trial in reversed(range(n + 1)):
        size = MIB + trial if name == "7-Zip" else 3 * MIB
        w.writerow(["test", 2, 2*MIB, cpus, trial, 1, name, size, trial*100 or 9999,
                    trial*200 or 9999, trial*4 or 9999, trial*8 or 9999, "yes"])
    data.seek(0)
    return list(parse(data, name))


rows = trials("7-Zip", 1, 2) + trials("QFold", 1, 3) + trials("QFold", 8, 2)
out = StringIO()
write(out, list(summarize(rows)))
out.seek(0)
a, b, c = list(csv.DictReader(out))
assert a["archive_bytes"] == str(MIB + 1.5) and a["min_bytes"] == str(MIB + 1)
assert a["create_ms"] == "150" and a["extract_ms"] == "300"
assert a["create_kib"] == "6" and a["max_extract_kib"] == "16"
assert [r["runs"] for r in (a, b, c)] == ["2", "3", "2"]
assert b["create_mib_s"] == "10" and b["median_saved_mib_s"] == "-5"
assert abs(float(a["median_saved_mib_s"]) - (7.5 - 10 / MIB)) < 0.000001
assert c["cpus"] == "8"


def reject(fn):
    try:
        list(fn())
    except ValueError:
        return
    raise AssertionError("accepted invalid measurements")


for broken in (rows[1:], rows[:2] + rows[3:], rows + rows[:1],
               [dict(rows[0], input_bytes=99)] + rows[1:],
               [dict(rows[0], round=4)] + rows[1:]):
    reject(lambda: summarize(broken))
for key, bad in [("verified", "no"), ("create_ms", "nan"), ("extract_ms", "-1"),
                 ("create_kib", "0"), ("round", "-1")]:
    data = StringIO()
    w = csv.DictWriter(data, fieldnames=COLUMNS)
    w.writeheader()
    w.writerow({**rows[0], key: bad})
    data.seek(0)
    reject(lambda: parse(data, "bad"))
print("CSV self-checks passed")
