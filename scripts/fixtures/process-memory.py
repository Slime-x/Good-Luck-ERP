"""Sample aggregate proportional resident memory on Linux for an isolated process tree."""

import re
import sys
import time
from pathlib import Path


def tree_memory(pid):
    pending = [pid]
    seen = set()
    total = 0
    while pending:
        item = pending.pop()
        if item in seen:
            continue
        seen.add(item)
        root = Path(f'/proc/{item}')
        try:
            for child_file in root.glob('task/*/children'):
                pending.extend(child_file.read_text().split())
            pss = re.search(r'^Pss:\s+(\d+)', (root / 'smaps_rollup').read_text(), re.M)
            total += int(pss[1]) if pss else 0
        except OSError:
            pass
    return total


if __name__ == '__main__':
    pid = sys.argv[1]
    peak = 0
    while Path(f'/proc/{pid}').exists():
        peak = max(peak, tree_memory(pid))
        time.sleep(0.15)
    print(f'Sampled process tree peak PSS: {peak / 1024:.1f} MiB')
