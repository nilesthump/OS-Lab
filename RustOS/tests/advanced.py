#!/usr/bin/env python3
"""Check independent harts, memory faults and a separate, disposable swap disk."""
import argparse
from pathlib import Path
import re
import tempfile
from unittest.mock import patch

import storage
from run import BINARY, machine


def field(text, name):
    m = re.search(r'\b' + name + r':? (\d+)', text)
    assert m, text
    return int(m[1])


def run(kernel):
    for count in (1, 2, 4):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "data.img"
            swap = Path(tmp) / "area.img" if count == 2 else None

            def command(kernel, disk, net):
                return machine(kernel, disk, net, count, swap)

            with patch.object(storage, 'machine', command), storage.boot(
                    kernel, root, 'initialized rustfs on /dev/vda') as check:
                check('nproc', f'\n{count}\n')
                check('lscpu', f'Online CPUs: {count}')
                before = field(check('free'), 'FramesUsed')
                check('smptest', f'distinct_harts={min(count, 2)}')
                check('cowtest', 'PASS COW parent=7 child=99')
                vm = check('vmstat')
                assert 0 < field(vm, 'cow_copies') < field(vm, 'fork_shared')
                assert field(vm, 'cow_faults') >= field(vm, 'cow_copies')
                check('forktest', 'PASS blocking pipe 73728 bytes EOF', 'PASS clone shared memory futex')
                if count == 4:
                    for _ in range(4):
                        check('busy &')
                    check('sleep 1')
                    cpus = check('lscpu')
                    assert len(re.findall(r'user slices [1-9]\d*', cpus)) == 4, cpus
                    check('pkill busy')
                    check('wait')
                if swap is None:
                    check('swapon --show', 'SwapTotal: 0 KiB')
                    check('swaptest', 'swap disabled')
                else:
                    check('lsblk', 'vda', 'vdb', '[SWAP]')
                    check('echo keep > /tmp/marker')
                    check('swapoff /dev/vdb', '/dev/vdb inactive')
                    check('swaptest', 'swap disabled')
                    check('su student', prompt=storage.STUDENT)
                    check('swapon /dev/vdb', 'permission denied', prompt=storage.STUDENT)
                    check('exit')
                    check('swapon /dev/vdb', '/dev/vdb active')
                    check('swaptest', 'PASS swap 320 pages verified and released')
                    status = check('cat /proc/swaps', 'SwapUsed: 0 KiB')
                    assert field(status, 'swap_in') >= 64
                    assert field(status, 'swap_out') >= field(status, 'swap_in')
                    check('cat /tmp/marker', '\nkeep\n')
                check('free', f'FramesUsed: {before}\n')
            if swap is not None:
                with swap.open('rb') as dev:
                    assert dev.read(14) == b'RUSTOS-SWAP-1\n'
                    # Last eviction covers a non-zero pattern placed by the user program.
                    assert any(dev.read())
                with storage.boot(kernel, root, 'mounted rustfs on /dev/vda') as check:
                    check('cat /tmp/marker', '\nkeep\n')
                    check('lsblk', 'vda', absent=('vdb',))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--kernel', type=Path, default=BINARY)
    run(parser.parse_args().kernel)
