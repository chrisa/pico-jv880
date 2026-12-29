"""Join picoem's instruction counts with the disassembly from the same build."""
import csv
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path


def instructions():
    function = ""
    for line in Path("out/pcm-pc.dis").read_text().splitlines():
        label = re.match(r"^[0-9a-f]+ <(.+)>:$", line)
        if label:
            function = label[1]
        fields = line.split("\t")
        if len(fields) >= 3 and re.fullmatch(r"[0-9a-f]+:", fields[0]):
            yield fields[0][:-1], (function, fields[2].split(".")[0], line)


def summarize(slots, steps, code):
    totals = defaultdict(Counter)
    with open(f"out/pcm-pc-{slots}.csv") as stream:
        for row in csv.DictReader(stream):
            name, op, line = code[row["pc"]]
            visits = int(row["visits0"]) + int(row["visits1"])
            group = totals[name]
            group["visits"] += visits
            for core in (0, 1):
                group[core] += int(row[f"cycles{core}"])
            if "[sp" in line and op.startswith(("ldr", "str")):
                group["stack"] += visits
    print(f"{slots} slots, per step, exclusive cycles by symbol")
    print("   core 0    core 1    visits  SP loads/stores   function")
    for name, group in sorted(totals.items(), key=lambda item: -max(item[1][0], item[1][1])):
        print(f'{group[0]/steps:9.1f} {group[1]/steps:9.1f} {group["visits"]/steps:9.1f}'
              f' {group["stack"]/steps:16.1f}   {name}')


if __name__ == "__main__":
    code = dict(instructions())
    for slots in sys.argv[2:]:
        summarize(slots, int(sys.argv[1]), code)
