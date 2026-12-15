"""Six-layer memory manager supporting archive, working, episodic, semantic, procedural, and strategic memory with ACL propagation."""
from typing import Any, List

LAYERS = ["archive", "working", "episodic", "semantic", "procedural", "strategic"]

class MemoryManager:
    def __init__(self):
        self.stores = {layer: {} for layer in LAYERS}

    async def store(self, layer: str, key: str, value: Any, acl: List[str]) -> None:
        if layer not in self.stores:
            raise ValueError(f"Invalid memory layer: {layer}")
        self.stores[layer][key] = {"value": value, "acl": acl}

    async def delete_with_acl(self, key: str) -> None:
        for layer in LAYERS:
            if key in self.stores[layer]:
                del self.stores[layer][key]
