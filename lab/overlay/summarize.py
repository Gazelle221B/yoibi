"""Validate per-seed reports and build a small, self-describing game exhibit."""
import csv
import json
from pathlib import Path
from statistics import mean

ROOT = Path(__file__).resolve().parent
CAPS = [6, 12, 20, 30]


def rows(name):
    with (ROOT / f"{name}.csv").open(encoding="utf-8-sig", newline="") as f:
        return list(csv.DictReader(f))


SCALED_JOINS = {"join-10k": 10_000, "join-large": 100_000, "join-1m": 1_000_000}
LARGE_MOTION = {"large12": 12, "large20": 20}

join = rows("join")
assert [int(x["cap"]) for x in join] == [*range(2, 21), 30]
scaled = []
for name, size in {"join": 1000, **SCALED_JOINS}.items():
    sample = join if name == "join" else rows(name)
    if name != "join":
        assert [int(x["cap"]) for x in sample] == [12, 20]
        scaled.extend(sample)
    for row in sample:
        assert int(row["nodes"]) == size
        assert sum(int(row[key]) for key in ("exact", "stalled", "timeout")) == int(row["trials"]) == 100
        assert 0 <= float(row["mean_recall"]) <= 1
        if int(row["exact"]):
            assert 0 <= int(row["p50_rounds_exact"]) <= int(row["p95_rounds_exact"]) <= 500


def join_record(row):
    return dict(cap=int(row["cap"]), exactOf100=int(row["exact"]),
                medianRoundsIfExact=int(row["p50_rounds_exact"]) if row["p50_rounds_exact"] else None)


out = {
    "kind": "virtual overlay, direct links only, no WebRTC",
    "selector": "MistLib 0.8.0-beta.6 DNVE3ConnectionBalancer",
    "joinProximity": [join_record(x) for x in join if int(x["cap"]) in CAPS],
    "joinProximityScale": [dict(nodes=int(x["nodes"]), **join_record(x)) for x in scaled],
    "motion": {"hz": 4, "aoiMeters": 10, "speedMps": [0, 20],
               "window": "(6s,end], arithmetic mean over seeds", "rows": []},
}
seen = {}
metrics = ["knn_recall", "aoi_recall", "aoi_precision", "lcc_share", "isolated_share"]
for name, expected in [("sweep", 72), ("fault", 27), ("scale", 12), ("long", 12),
                       *((name, 3) for name in LARGE_MOTION)]:
    data = rows(name)
    assert len(data) == expected, (name, len(data))
    groups = {}
    for row in data:
        n, k, seed = (int(row[key]) for key in ("nodes", "cap", "seed"))
        event, phase, mode = (row[key] for key in ("event", "phase", "mode"))
        if name in LARGE_MOTION:
            assert (n, k, mode, event, seed) == (100_000, LARGE_MOTION[name], "guard", "Normal", 1)
            assert 1 <= int(row["end_components"]) <= n
        else:
            assert n == (10000 if name == "scale" else 1000) and k in CAPS
        assert int(row["hz"]) == 4 and 0 <= float(row["degree"]) <= k
        assert int(row["ticks"]) == {"0-4s": 16, "4-6s": 8, "after6s": 976 if name == "long" else 16}[phase]
        assert all(0 <= float(row[m]) <= 1 for m in metrics)
        assert float(row["min_lcc_share"]) <= float(row["lcc_share"]) + 1e-6
        assert float(row["active"]) == (800 if event == "Churn" and phase == "4-6s" else n)
        if event == "Split" and phase != "0-4s" or event == "Reseed" and phase == "4-6s":
            assert float(row["lcc_share"]) <= 0.5
        key = (name, k, mode, event, phase, seed)
        assert key not in seen
        seen[key] = row
        if phase == "after6s":
            groups.setdefault((n, k, mode, event), []).append(row)
    for (n, k, mode, event), group in groups.items():
        seeds = sorted(int(x["seed"]) for x in group)
        assert seeds == ([1] if name in ("long", "scale", *LARGE_MOTION) else [1, 2, 3])
        record = dict(nodes=n, cap=k, mode=mode, event=event, seeds=len(group),
                      endSeconds=250 if name == "long" else 10)
        record.update({m: round(mean(float(x[m]) for x in group), 6) for m in metrics})
        out["motion"]["rows"].append(record)
        print(n, k, mode, event, record["endSeconds"], *(record[m] for m in metrics))

for seed in (1, 2, 3):
    for event in ("Split", "Reseed", "Churn"):
        before = seen["fault", 12, "guard", event, "0-4s", seed]
        assert before == dict(seen["sweep", 12, "guard", "Normal", "0-4s", seed], event=event)
    assert seen["fault", 12, "guard", "Reseed", "4-6s", seed] == dict(
        seen["fault", 12, "guard", "Split", "4-6s", seed], event="Reseed")
for k in CAPS:
    for phase in ("0-4s", "4-6s"):
        assert seen["sweep", k, "guard", "Normal", phase, 1] == seen["long", k, "guard", "Normal", phase, 1]
(ROOT / "exhibit.json").write_text(json.dumps(out, separators=(",", ":"), allow_nan=False) + "\n", encoding="utf-8")
