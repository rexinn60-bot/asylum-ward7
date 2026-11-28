#!/usr/bin/env python3
"""Generate assets/map.txt (the 48x48 asylum map) and validate its connectivity.

Legend:
  # brick wall   = tiled wall   % barred gate frame   : padded wall   | window bars   B blood wall
  C concrete wall  M mossy brick  A graffiti wall  W wooden wall  G exit gate  D locked door (keycard)  d plain door
  . ward floor  , basement floor  _ courtyard floor
  P spawn  1/2/3 fuses  K keycard  a/b/c batteries  X breaker  E patient  o light source
"""
W = H = 48
rows = []

def r(*parts):
    s = "".join(parts)
    assert len(s) == W, (len(s), s)
    return list(s)

# 0..4 thick top wall
for _ in range(5):
    rows.append(r("#" * W))

# 5..7 north hall (reception) with two tiled pillars
rows.append(r("###", "." * 7, "=", "." * 11, "=", "." * 11, "=", "." * 10, "###"))
rows.append(r("###", "." * 42, "###"))
rows.append(r("###", "." * 13, "=", "." * 11, "=", "." * 11, "=", "." * 4, "###"))

# 8 south wall of the hall: west passage / main corridor mouth / door to the ward
rows.append(r("###", "=", "...", "=" * 17, "...", "=" * 9, "d", "=" * 8, "###"))
# 9 north wall of each room
rows.append(r("###", "=", "...", "=" * 17, "...", "=" * 18, "###"))

# 10..16 holding cells (left) + ward (right)
for _ in range(7):
    rows.append(r("###", "=", "...", "=", "." * 6, "=", "." * 6, "=" * 3, "...", "=", "." * 17, "###"))

# 17 south wall of the cells, two doors
rows.append(r("###", "=", "...", ":" * 3, "d", ":" * 6, "d", ":" * 6, "...", "." * 18, "###"))
# 18..20 west corridor + main corridor + ward
for i in range(3):
    rows.append(r("###", "=", "." * 20, "...", "=", ("D" if i == 1 else "="), "." * 16, "###"))

# 21..22 south wall of the corridor (ward continues)
for _ in range(2):
    rows.append(r("###", "#" * 21, "...", "." * 18, "###"))
# 23 south wall of the ward
rows.append(r("###", "#" * 21, "...", "=" * 18, "###"))
# 24 mid wall (the main corridor continues south)
rows.append(r("###", "#" * 21, "...", "#" * 18, "###"))

# 25..34 operating theatre (left) / hall (centre) / chapel (right)
for i in range(10):
    th = "B"          # east wall of the theatre: blood wall
    ch = "W"          # west wall of the chapel: wooden wall
    if i == 4:        # y=29: two doors
        th = "d"
        ch = "d"
    rows.append(r("###", "." * 11, th, "." * 14, ch, "." * 13, "==", "###"))

# 35 south partition (corridor leads to the courtyard)
rows.append(r("###", "#" * 21, "...", "#" * 18, "###"))
# 36..37 north part of the courtyard
for _ in range(2):
    rows.append(r("###", "#" * 21, "_" * 21, "###"))

# 38..44 morgue (left, concrete) + courtyard (right)
for y in range(38, 45):
    if y == 41:  # only exit from the morgue: one door plus two cramped cells
        rows.append(r("###", "#", "," * 17, "d", "__", "_" * 21, "###"))
    else:
        rows.append(r("###", "#", "," * 17, "CCC", "_" * 21, "###"))

# 45 south wall of the morgue
rows.append(r("###", "#" * 21, "_" * 21, "###"))
# 46 bottom border + exit gate
rows.append(r("###", "#" * 30, "GGG", "#" * 9, "###"))
# 47
rows.append(r("#" * W))

grid = [list(x) for x in rows]

def put(x, y, ch):
    assert 0 <= x < W and 0 <= y < H
    assert grid[y][x] in ". ,_", (x, y, grid[y][x])
    grid[y][x] = ch

# ---- items / characters / light sources ----
put(9, 11, "P")           # spawn: a padded holding cell

put(11, 10, "|") if False else None
grid[10][11] = "|"        # cell A window bars

grid[17][12] = "A"        # graffiti on the corridor wall

put(17, 12, "K")          # keycard: cell B
put(8, 30, "1")           # fuse 1: operating theatre
put(40, 14, "2")          # fuse 2: ward
put(18, 44, "3")          # fuse 3: morgue

put(6, 6, "a")            # battery
put(36, 6, "b")
put(30, 40, "c")

put(8, 43, "X")           # breaker, deep inside the morgue

put(38, 20, "E")          # patient
put(10, 33, "E")
put(30, 42, "E")

for (x, y) in [(15, 6), (41, 11), (10, 28), (36, 28), (24, 30), (10, 41), (34, 39),
               (6, 19), (30, 19), (41, 20), (8, 33), (16, 27), (24, 36), (18, 43)]:
    put(x, y, "o")        # emergency light

for x in range(20, 24):
    grid[36][x] = "M"     # moss on the courtyard wall

# ---- furniture and obstacles, giving the big rooms depth and cover ----
def furn(x, y, ch="%"):
    assert grid[y][x] in ". ,_", (x, y, grid[y][x])
    grid[y][x] = ch

# ward: beds and curtains
for x in range(30, 33): furn(x, 12)
for x in range(38, 41): furn(x, 12)
for x in range(30, 33): furn(x, 16)
for x in range(38, 41): furn(x, 16)
for y in range(10, 14): furn(36, y, "=")

# theatre: operating table and instrument cabinet
for x in range(5, 9): furn(x, 31)
for x in range(11, 14): furn(x, 26)
furn(5, 27); furn(6, 27)

# morgue: autopsy tables
for x in range(6, 9): furn(x, 39)
for x in range(11, 14): furn(x, 39)
for x in range(15, 18): furn(x, 42)

# chapel: pews
for y in (27, 30, 33):
    for x in range(32, 40): furn(x, y, "W")

# courtyard: wooden crates
furn(26, 38); furn(27, 38); furn(42, 44); furn(43, 38)
furn(38, 41)

text = "\n".join("".join(row) for row in grid)

# ---- validation ----
assert all(len(l) == W for l in text.split("\n")) and len(text.split("\n")) == H

walk = set(".P123KabcXEo_,_|d")
start = None
items = {}
for y in range(H):
    for x in range(W):
        c = grid[y][x]
        if c == "P":
            start = (x, y)
        if c in "123PX":
            items[c] = (x, y)

from collections import deque
seen = {start}
dq = deque([start])
while dq:
    x, y = dq.popleft()
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        nx, ny = x + dx, y + dy
        if 0 <= nx < W and 0 <= ny < H and (nx, ny) not in seen:
            c = grid[ny][nx]
            if c in walk:
                seen.add((nx, ny))
                dq.append((nx, ny))

unreached = [k for k, p in items.items() if p not in seen]
print("reachable cells:", len(seen), " unreachable targets:", unreached)
assert not unreached

# the cells in front of the gate must be reachable
assert (34, 45) in seen

open("assets/map.txt", "w").write(text + "\n")
print(text)
print("map written: 48x48")
