"""Files of a server with Multiverse, made up as its documentation describes them, and what the game
saves with a player, for the trials of moving over."""

import gzip
import hashlib
import json
import struct
import uuid

VERSION = 5141


def tag(value):
    """A value as the game writes it: its kind and its bytes."""
    match value:
        case bool():
            return 1, struct.pack(">b", value)
        case int():
            return 3, struct.pack(">i", value)
        case float():
            return 5, struct.pack(">f", value)
        case str():
            return 8, struct.pack(">H", len(value.encode())) + value.encode()
        case ("double", number):
            return 6, struct.pack(">d", number)
        case ("byte", number):
            return 1, struct.pack(">b", number)
        case list():
            kinds = [tag(one) for one in value]
            return 9, struct.pack(">bi", kinds[0][0] if kinds else 0, len(kinds)) + b"".join(one[1] for one in kinds)
        case dict():
            out = b""
            for name, one in value.items():
                kind, content = tag(one)
                out += struct.pack(">bH", kind, len(name)) + name.encode() + content
            return 10, out + b"\0"


def nbt(value):
    return b"\x0a\0\0" + tag(value)[1]


def id_of(name):
    """The UUID of a player on a server that asks nobody who they are."""
    return uuid.UUID(bytes=hashlib.md5(f"OfflinePlayer:{name}".encode()).digest(), version=3)


def saved(name, items, world="minecraft:overworld", place=(8.0, -60.0, 8.0)):
    """What the game keeps of a player with these items: slot, id, number."""
    data = {
        "DataVersion": VERSION,
        "Dimension": world,
        "Pos": [("double", axis) for axis in place],
        "Rotation": [0.0, 0.0],
        "Health": 20.0,
        "foodLevel": 20,
        "playerGameType": 0,
        "Inventory": [{"Slot": ("byte", slot), "id": item, "count": count} for slot, item, count in items],
    }
    return gzip.compress(nbt(data), 1)


def item(kind, count, components=None):
    own = {"==": "ItemStack", "DataVersion": VERSION, "id": f"minecraft:{kind}", "count": count, "schema_version": 1}
    return own | ({"components": components} if components else {})


def profile(slots, **more):
    """What a file has for survival: items by slot, numbers in `stats` and anything else."""
    stats = {"hp": "20.0", "fl": "20", "sa": "5.0", "el": "0", "xp": "0.0"} | more.pop("stats", {})
    own = {"inventoryContents": {str(slot): one for slot, one in slots.items()}, "armorContents": {}, "enderChestContents": {}}
    return json.dumps({"SURVIVAL": own | {"stats": stats, "potions": []} | more})


def world(name, seed, **more):
    own = {"alias": "", "pvp": True, "difficulty": "easy", "gamemode": "survival"} | more
    return own | {"read-only": {"environment": "normal", "legacy-world-name": name, "seed": seed}, "version": 1.3}


def write(folder, files):
    for name, content in files.items():
        path = folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(content, dict):
            content = json.dumps(content, indent=1)
        path.write_bytes(content if isinstance(content, bytes) else content.encode())


def server(seeds):
    """The settings of a server with the worlds Arena, build and islands, whose seeds these are."""
    spawn = {"==": "MVSpawnLocation", "x": 30.5, "y": -60.0, "z": 30.5, "pitch": 0.0, "yaw": 90.0}
    box = "Arena:{0}.0,-60.0,{0}.0:{0}.0,-58.0,{1}.0"
    return {
        "Multiverse-Core/worlds.yml": {
            "minecraft:overworld": world("world", 1),
            "minecraft:arena": world("Arena", seeds["arena"], pvp=False, **{"spawn-location": spawn, "player-limit": 12}),
            "minecraft:build": world("build", seeds["build"], difficulty="peaceful"),
            "minecraft:islands": world("islands", seeds["islands"], generator="NoSuchPlugin:1"),
            "minecraft:lost": world("lost", 5),
        },
        "Multiverse-Core/anchors.yml": {"anchors": {"hub": "Arena:8.50,-60.00,8.50:0.00:90.00"}},
        "Multiverse-Core/config.yml": {"world": {"enforce-access": False}, "event-priority": {"player-portal": "high"}},
        "Multiverse-Portals/portals.yml": {
            "portals": {
                "out": {"location": box.format(12, 14), "action": {"type": "multiverse-destination", "value": "w:world"}},
                "wet": {"location": box.format(20, 22), "action": {"type": "command", "value": "console:say %player% is wet"}},
            }
        },
        "Multiverse-NetherPortals/links.yml": {"nether": {"arena": "build"}},
        "Multiverse-Inventories/groups.yml": {
            "groups": {
                "default": {"worlds": ["world", "world_nether", "world_the_end"], "shares": ["all"]},
                "games": {"worlds": ["arena", "build"], "shares": ["all"]},
            }
        },
        "Multiverse-Inventories/config.yml": {"share-handling": {"active-optional-shares": []}, "first-run": False},
    }


def player(name, last="world", groups=(), worlds=()):
    """The files of a player: `groups` and `worlds` are pairs of a name and a profile."""
    id = id_of(name)
    files = {f"players/{id}.json": {"playerData": {"lastWorld": last, "lastKnownName": name, "loadOnLogin": False}}}
    files |= {f"groups/{group}/{name}.json": own for group, own in groups}
    files |= {f"worlds/{world}/{name}.json": own for world, own in worlds}
    return {f"Multiverse-Inventories/{file}": own for file, own in files.items()}


def record(data):
    """The record SoulWorlds keeps in the data of a player, as its fields; `None` if there is none."""
    data = gzip.decompress(data)
    start = data.find(b"\x07\0\x11soulworlds:record")
    if start < 0:
        return None
    start += 20
    (length,) = struct.unpack(">i", data[start : start + 4])
    rest, fields = data[start + 5 : start + 4 + length], []
    while rest:
        kind, length = struct.unpack("<BI", rest[:5])
        fields.append((kind, rest[5 : 5 + length]))
        rest = rest[5 + length :]
    return fields
