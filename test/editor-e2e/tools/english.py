"""english.py FILES: prints every line with Korean letters, and fails if there is one."""
import re, sys

bad = 0
for name in sys.argv[1:]:
    with open(name, encoding="utf-8") as file:
        for number, line in enumerate(file, 1):
            if re.search("[\u1100-\u11ff\u3130-\u318f\uac00-\ud7a3]", line):
                bad = 1
                print(f"{name}:{number}: {line.rstrip()}")
sys.exit(bad)
