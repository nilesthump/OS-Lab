#!/usr/bin/env python3
"""Exercise the shell interpreter inside a disposable, offline RV64 guest."""
import argparse
from pathlib import Path

from network import BINARY, guest


def run(kernel):
    with guest(kernel, False) as check:
        check('a=3 b=$((a + 4)); echo "$a-$b"', "\n3-7\n")
        check("echo $((1 + 2 * (3 + 4) - 8 / 2))", "\n11\n")
        check('echo "$((($b << 2) | 1))" $((7 % 4)) $((-3 < -1))', "\n29 3 1\n")
        check("echo $((8 / 0))", "division by zero")
        check("echo $((9223372036854775807 + 1))", "arithmetic overflow")
        check(r"""echo '$(echo no)' \$a '$((2+3))'""", "\n$(echo no) $a $((2+3))\n")
        check(r"""echo "first=$(printf 'hello\n\n')!" """, "\nfirst=hello!\n")
        check('echo "$(echo "n=$(seq 4 | wc -l)")"', "\nn=4\n")
        check('echo $(( $(seq 3 | tail -n1) + 10 ))', "\n13\n")
        check('echo "$(cd /tmp; a=99; echo $a,$PWD) -> $a,$PWD"', "\n99,/tmp -> 3,/\n")
        check("text='x; touch /tmp/no'; echo $text; test -e /tmp/no || echo safe",
              "\nx; touch /tmp/no\nsafe\n")
        check('if false; then touch /tmp/no; elif [ $b -eq 7 ]; then echo ok; else echo nope; fi',
              "\nok\n", absent=("\nnope\n",))
        check('if test -f /tmp/no; then echo fail; else echo alternative; fi', "\nalternative\n")
        check('s=0; for j in $(seq 5); do s=$((s+j)); done; echo total=$s', "\ntotal=15\n")
        check('for w in "two words" "" three; do echo "[$w]"; done',
              "\n[two words]\n[]\n[three]\n")
        check('i=3; while [ $i -gt 0 ]; do echo $i; i=$((i-1)); done', "\n3\n2\n1\n")
        check('until [ $i -ge 3 ]; do i=$((i+1)); done; echo i=$i', "\ni=3\n")
        check('for i in a b c d; do if [ $i = b ]; then continue; fi; '
              'if [ $i = d ]; then break; fi; echo $i; done', "\na\nc\n")
        check("sh -c 'for i in 2 3; do for j in 4 5; do echo $((i*j)); done; done'",
              "\n8\n10\n12\n15\n")
        check(r"""printf '#! /bin/sh\nsum=0 # start\nfor n in $(seq 4)\ndo\n"""
              r"""sum=$((sum+n))\ndone\nif [ $sum -eq 10 ]\nthen\necho sum=$sum\nfi\n' > /tmp/test.sh""")
        check('source /tmp/test.sh; echo saved=$sum', "\nsum=10\nsaved=10\n")
        check('sh /tmp/test.sh | tr a-z A-Z', "\nSUM=10\n")
        check('touch /tmp/no; if true; then echo unfinished', "expected fi")
        check('test -e /tmp/no || echo parsed-first', "\nparsed-first\n")
        check('echo $(echo missing', "unclosed substitution")
        check('break', 'outside loop')
        check('while true; do :; done', 'script step limit')
        check('echo ready', "\nready\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", type=Path, default=BINARY)
    run(parser.parse_args().kernel)
