# Drywall

Drywall walls are drawn with the Wall tool: pick a type of the **Drywall** family in the
Properties type selector (partitions single, staggered, double and triple; counter-walls;
linings; shaft walls). Joins, hosting, Edit Profile and Attach Top/Base are the wall's.

The plugin keeps each type's system (frames, stud profile and spacing, insulation, board
layers per side) and computes, from the wall's outline, doors and holes:
studs (jambs follow each door, cripples above it), tracks along every non-vertical edge,
board strips staggered by layer and side, packed into full boards, insulation and consumables.

These values are **fields of the Walls category** in the normal schedules (Properties →
Fields): studs (n., m), tracks (m), boards side A/B (m²), full boards, insulation (m²),
screws, profile screws, anchors, seal tape, joint tape, compound, Rw, EI, weight and maximum
height (generic catalogue, not tested). A wall taller than its system's maximum height is
listed in the warnings.
