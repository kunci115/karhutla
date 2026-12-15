# The MCP server

`karhutla mcp --input <FIRMS csv or directory>...` is a
[Model Context Protocol](https://modelcontextprotocol.io) server on standard
input and output (JSON-RPC 2.0, one message per line). An agent that speaks MCP
can ask for the hotspot history of an area without writing any code. Nothing is
written to disk and nothing leaves the machine.

The hotspot files are read on the first request and kept in memory: 4 seconds
and about 1.2 GB for Indonesia 2012–2025. Files of one satellite are accepted (S-NPP, NOAA-20 or NOAA-21; `data_info` and every report name it)
(`karhutla report` takes one satellite per run).

## Set it up

For Claude Desktop or any client with an `mcpServers` setting:

```json
{
  "mcpServers": {
    "karhutla": {
      "command": "karhutla",
      "args": ["mcp", "--input", "/path/to/data/firms"]
    }
  }
}
```

For Claude Code: `claude mcp add karhutla -- karhutla mcp --input /path/to/data/firms`.
Use a directory that holds the `.csv` files of one satellite, or list the files. Two satellites in one server are refused.

## Tools

| Tool | Arguments | Returns |
|---|---|---|
| `data_info` | none | `record` (first and last year), `data_gaps` (days with no row anywhere), `inputs` (files with SHA-256), `linker`, `filter` |
| `area_report` | `area`: GeoJSON Polygon, MultiPolygon, Feature or FeatureCollection, as an object or as text. `periods`: return periods in years, optional | the report of [report.md](report.md) as JSON text, with a `run` block |

A wrong argument (a Point instead of a polygon, an area smaller than one cell, a
return period below 1) comes back as a normal result with `isError: true` and a
message the agent can read and act on. An unknown tool is a JSON-RPC error
(`-32602`), an unknown method `-32601`, text that is not JSON `-32700`.

## What an agent must not say

The tool descriptions carry these, and the report's `caveats` repeat them:

- Hectares under hotspots are not burned area (2 to 3 times larger in
  Indonesia, [validation-v0.1.md](validation-v0.1.md); about half in
  Brazil, [brazil-test.md](brazil-test.md)).
- A hotspot group is not a count of fires.
- A year with `days_without_data` reads low.
- A return period longer than the record is the worst year seen, not a forecast.

## Limits

One process holds one data set. There is no way to add files while it runs, and
no tool for the hazard, spread or loss models: their skill is too small to hand
to an agent as a forecast.
