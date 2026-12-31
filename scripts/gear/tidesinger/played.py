"""The bodies with only the clips a Tidesinger plays (reviewed.json, `never_played`)."""
import json
import os

import kitpose


class Kit(kitpose.Kit):
    def __init__(self, name):
        super().__init__(name)
        home = os.path.join(os.path.dirname(os.path.abspath(__file__)), "reviewed.json")
        skip = tuple(json.load(open(home))["never_played"])
        self.clips = {n: x for n, x in self.clips.items() if not n.startswith(skip)}
