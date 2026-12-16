"""Collect candidate sizes from local planner logs, including rejected trials."""

import argparse
import csv
from pathlib import Path


def collect(work, path):
    with path.open(encoding="utf8", newline="") as f:
        plans = list(csv.DictReader(f))
    rows = []
    for plan in plans:
        group, name = plan["group"], plan["input"]
        log = work / f"{group}-{name}.log"
        index = 0
        offers = []
        payload = 0
        for line in log.read_text(encoding="utf8").splitlines():
            fields = dict(token.split("=", 1) for token in line.split())
            if "candidate" in fields:
                offers.append(
                    (int(fields["candidate"]), int(fields["bytes"]), int(fields["limit"]))
                )
            elif "selection" in fields:
                size = int(fields["limit"])
                if [k for k, _, _ in offers] not in ([23, 2], [23, 2, 2]) or any(
                    limit != size for _, _, limit in offers
                ):
                    raise ValueError("bad frame trial")
                rows.append(
                    [
                        group,
                        name,
                        index,
                        fields["old"],
                        size,
                        offers[0][1],
                        offers[1][1],
                        offers[2][1] if len(offers) == 3 else "",
                        fields["selection"],
                        fields["bytes"],
                    ]
                )
                offers.clear()
                index += 1
                payload += size
        if offers or payload + 13 * index + 57 != int(plan["previous"]):
            raise ValueError("incomplete frame trials")
    with path.with_name("trials.csv").open("w", newline="", encoding="utf8") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(
            [
                "group",
                "input",
                "frame",
                "previous_tag",
                "previous_bytes",
                "rans_bytes",
                "zstd3_bytes",
                "zstd19_bytes",
                "selected_tag",
                "selected_bytes",
            ]
        )
        w.writerows(rows)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work", type=Path)
    p.add_argument("plans", type=Path)
    a = p.parse_args()
    collect(a.work, a.plans)
