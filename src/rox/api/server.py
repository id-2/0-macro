"""API, UI, and MCP endpoints for search, graph, source coverage, and reprocessing."""
from fastapi import FastAPI
from pydantic import BaseModel

app = FastAPI(title="Rox Knowledge Intelligence API")

class SearchQuery(BaseModel):
    query: str
    top_k: int = 10

@app.post("/api/search")
async def api_search(payload: SearchQuery):
    return {"results": [], "provenance": []}

@app.get("/api/coverage")
async def api_coverage():
    return {"sources": {}, "status": "active"}

@app.post("/api/reprocess")
async def api_reprocess(source: str):
    return {"status": "queued", "source": source}
