"""The packages that astraOS is made of (image/packages.txt), for one kind of processor."""
import os
HERE = os.path.dirname(os.path.abspath(__file__))

def names(arch):
    """A line that begins with the name of a processor ("x86_64:") counts only there."""
    out = []
    for l in open(HERE + "/packages.txt"):
        only, colon, rest = l.split("#")[0].partition(":")
        if not colon: rest = only
        elif only.strip() != arch: continue
        out += rest.split()
    return out

# what is installed along with the system, but would be too much for the live
# one, which is held in memory: it lies beside it on the stick
def beside(arch): return ["protontnu"] if arch == "x86_64" else []
